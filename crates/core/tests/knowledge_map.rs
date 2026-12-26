//! Knowledge map (D-63) on all seven built-in packs, the solids lab and a generated pack
//! (the live stage 05b draft, `packs/fixtures/generated/pythagoras.json`), and the plan
//! graph view with done, current, next and locked nodes.

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::map::{MapCategory, NodeState, TaskEvidence, knowledge_map, plan_graph};
use atlas_core::model::{NodeId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::plan::{PlanBook, PlanNode, StudyConstraints};
use atlas_core::review::Grade;

const BUILT_IN: [&str; 7] = [
    "sine",
    "parabola",
    "slope",
    "harmonic",
    "ohm",
    "binary-search",
    "powers-of-two",
];

fn load(path: &str) -> Pack {
    let path = format!("{}/../../packs/{path}", env!("CARGO_MANIFEST_DIR"));
    Pack::parse(&std::fs::read_to_string(path).expect("pack file")).expect("valid pack")
}

fn every_pack() -> Vec<Pack> {
    let mut packs: Vec<Pack> = BUILT_IN
        .iter()
        .map(|n| load(&format!("{n}.json")))
        .collect();
    packs.push(atlas_core::lab::solids_pack().expect("lab pack"));
    packs.push(load("fixtures/generated/pythagoras.json"));
    packs
}

fn ev(task: &TaskId, grade: Grade, t: i64) -> TaskEvidence {
    TaskEvidence {
        task: task.clone(),
        grade,
        at: UtcMillis(t),
        corrected: false,
    }
}

#[test]
fn every_pack_maps_with_a_stable_layered_layout() {
    let packs = every_pack();
    assert_eq!(packs.len(), 9);
    assert!(packs.iter().any(|p| p.id().as_str().starts_with("gen.")));
    for pack in &packs {
        let empty = knowledge_map(pack, &[]);
        assert_eq!(
            empty.nodes.len(),
            pack.tasks().len(),
            "{}",
            pack.id().as_str()
        );
        // Unknown stays unknown.
        assert!(
            empty
                .nodes
                .iter()
                .all(|n| n.category == MapCategory::Unknown)
        );
        assert_eq!(
            empty.counts[&MapCategory::Unknown] as usize,
            pack.tasks().len()
        );
        // Layers: a prerequisite is always in a lower layer; (layer, order) is unique.
        let layer: BTreeMap<&TaskId, u32> = empty.nodes.iter().map(|n| (&n.id, n.layer)).collect();
        for l in &empty.links {
            assert!(
                layer[&l.from] < layer[&l.to],
                "{}: {:?}",
                pack.id().as_str(),
                l
            );
        }
        let slots: BTreeSet<(u32, u32)> = empty.nodes.iter().map(|n| (n.layer, n.order)).collect();
        assert_eq!(slots.len(), empty.nodes.len());
        assert_eq!(
            empty.layers,
            empty.nodes.iter().map(|n| n.layer).max().unwrap_or(0) + 1
        );
        let links: usize = pack.tasks().iter().map(|t| t.requires.len()).sum();
        assert_eq!(empty.links.len(), links);
        assert!(empty.nodes.iter().filter(|n| n.goal).count() >= 1);
        // Roots are ready, anything with a prerequisite is not yet.
        for (n, t) in empty.nodes.iter().zip(pack.tasks()) {
            assert_eq!(n.ready, t.requires.is_empty());
        }
        // Deterministic.
        assert_eq!(empty, knowledge_map(pack, &[]));

        // Every category, one per task in turn.
        let grades = Grade::ALL;
        let evidence: Vec<TaskEvidence> = pack
            .tasks()
            .iter()
            .enumerate()
            .map(|(i, t)| ev(&t.id, grades[i % grades.len()], i as i64))
            .collect();
        let map = knowledge_map(pack, &evidence);
        for (i, n) in map.nodes.iter().enumerate() {
            let g = grades[i % grades.len()];
            let want = match g {
                Grade::NotYet => MapCategory::NotYet,
                Grade::Assisted => MapCategory::Assisted,
                Grade::WeakFirstTry | Grade::FirstTry => MapCategory::FirstTry,
                Grade::AfterRetries => MapCategory::AfterRetries,
                Grade::DelayedTransfer => MapCategory::DelayedTransfer,
            };
            assert_eq!(n.category, want);
            assert_eq!(n.weak, g == Grade::WeakFirstTry);
            assert_eq!(n.evidence, 1);
            assert_eq!(n.last_utc, Some(UtcMillis(i as i64)));
        }
        let total: u32 = map.counts.values().sum();
        assert_eq!(total as usize, pack.tasks().len());
    }
}

#[test]
fn the_strongest_evidence_colours_a_node() {
    let sine = load("sine.json");
    let t = &sine.tasks()[0].id;
    let map = knowledge_map(
        &sine,
        &[
            ev(t, Grade::NotYet, 1),
            ev(t, Grade::FirstTry, 2),
            ev(t, Grade::Assisted, 3),
            ev(t, Grade::WeakFirstTry, 4),
        ],
    );
    let n = &map.nodes[0];
    assert_eq!(n.category, MapCategory::FirstTry);
    assert!(!n.weak, "a produced first try beats a guess");
    assert_eq!((n.evidence, n.last_utc), (4, Some(UtcMillis(4))));
    // Links are met by independent success only; help does not unlock.
    let child = sine
        .tasks()
        .iter()
        .find(|x| x.requires.contains(t))
        .expect("a task requires the first");
    let helped = knowledge_map(&sine, &[ev(t, Grade::Assisted, 1)]);
    let node = helped
        .nodes
        .iter()
        .find(|n| n.id == child.id)
        .expect("node");
    assert!(!node.ready);
    let solved = knowledge_map(&sine, &[ev(t, Grade::AfterRetries, 1)]);
    let node = solved
        .nodes
        .iter()
        .find(|n| n.id == child.id)
        .expect("node");
    assert!(node.ready);
    assert!(solved.links.iter().any(|l| &l.from == t && l.met));
    // Evidence for a task the pack does not have is ignored.
    let stray = TaskId::new("not-in-pack").expect("id");
    assert_eq!(
        knowledge_map(&sine, &[ev(&stray, Grade::FirstTry, 1)]),
        knowledge_map(&sine, &[])
    );
}

fn node(id: &str, requires: &[&str]) -> PlanNode {
    PlanNode {
        id: NodeId::new(id).expect("id"),
        title: format!("Node {id}"),
        requires: requires
            .iter()
            .map(|r| NodeId::new(*r).expect("id"))
            .collect(),
        minutes: 30,
    }
}

#[test]
fn plan_graph_marks_done_current_next_and_locked() {
    let mut book = PlanBook::new();
    let c = StudyConstraints {
        days_per_week: 4,
        minutes_per_session: 30,
        weeks: 4,
    };
    let p = book
        .propose(
            "Waves",
            c,
            vec![
                node("sine", &[]),
                node("slope", &[]),
                node("harmonic", &["sine"]),
                node("waves", &["harmonic", "slope"]),
            ],
        )
        .expect("proposal");
    book.apply(p, &BTreeSet::new()).expect("applied");
    let content = &book.active().expect("active").content;
    let id = |s: &str| NodeId::new(s).expect("id");
    let state = |g: &atlas_core::map::PlanGraph, s: &str| {
        g.nodes.iter().find(|n| n.id == id(s)).expect("node").state
    };

    let g = plan_graph(content, &BTreeSet::new());
    assert_eq!(state(&g, "sine"), NodeState::Current);
    assert_eq!(state(&g, "slope"), NodeState::Next);
    assert_eq!(state(&g, "harmonic"), NodeState::Locked);
    assert_eq!(state(&g, "waves"), NodeState::Locked);
    assert_eq!(g.current, Some(id("sine")));
    assert_eq!(g.layers, 3);
    assert_eq!(g.links.len(), 3);

    let done: BTreeSet<NodeId> = [id("sine"), id("unknown-node")].into_iter().collect();
    let g = plan_graph(content, &done);
    assert_eq!(state(&g, "sine"), NodeState::Done);
    assert_eq!(state(&g, "slope"), NodeState::Current);
    assert_eq!(state(&g, "harmonic"), NodeState::Next);
    assert_eq!(state(&g, "waves"), NodeState::Locked);
    assert!(g.links.iter().any(|l| l.from == id("sine") && l.met));

    // Placement: a placed node counts as done and is flagged.
    let placed = book.propose_placement(&[id("slope")]).expect("placement");
    book.apply(placed, &BTreeSet::new()).expect("applied");
    let content = &book.active().expect("active").content;
    let g = plan_graph(content, &[id("sine"), id("harmonic")].into_iter().collect());
    assert_eq!(state(&g, "slope"), NodeState::Done);
    assert!(
        g.nodes
            .iter()
            .find(|n| n.id == id("slope"))
            .expect("node")
            .placed
    );
    assert_eq!(state(&g, "waves"), NodeState::Current);
    let all: BTreeSet<NodeId> = ["sine", "slope", "harmonic", "waves"]
        .map(id)
        .into_iter()
        .collect();
    let g = plan_graph(content, &all);
    assert_eq!(g.current, None);
    assert!(g.nodes.iter().all(|n| n.state == NodeState::Done));
}
