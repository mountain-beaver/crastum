//! Mixed-topic checks (out/02 limitation): one run over several packs with seeded
//! interleaving and the same exam rules as a single-pack run (help locked, no verdict
//! before finish, produced answers only in a delayed transfer, snapshot round trip).

use atlas_core::assessment::{AssessmentError, AssessmentKind, AssessmentRun, Item, mixed_items};
use atlas_core::model::{RunId, UtcMillis};
use atlas_core::pack::Pack;

fn load(name: &str) -> Pack {
    let path = format!("{}/../../packs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Pack::parse(&std::fs::read_to_string(path).expect("pack file")).expect("valid pack")
}

fn groups(kind: AssessmentKind) -> Vec<Vec<Item>> {
    ["sine", "ohm", "powers-of-two"]
        .into_iter()
        .map(|n| mixed_items(&load(n), kind))
        .collect()
}

fn rid(s: &str) -> RunId {
    RunId::new(s).expect("id")
}

fn start(seed: u64, per_pack: Option<usize>) -> AssessmentRun {
    AssessmentRun::start_mixed(
        rid("mix"),
        AssessmentKind::QuickCheck,
        groups(AssessmentKind::QuickCheck),
        per_pack,
        seed,
        UtcMillis(0),
    )
    .expect("mixed run")
}

fn packs_in_order(run: &AssessmentRun) -> Vec<String> {
    run.sources()
        .iter()
        .map(|s| s.expect("source").pack.as_str().to_owned())
        .collect()
}

#[test]
fn mixed_check_interleaves_packs_with_a_seed() {
    let run = start(11, Some(3));
    assert_eq!(run.order().len(), 9);
    let packs = packs_in_order(&run);
    for w in packs.windows(2) {
        assert_ne!(w[0], w[1], "two items of one pack in a row: {packs:?}");
    }
    // Each pack contributes exactly three.
    for p in ["atlas.sine", "atlas.ohm", "atlas.powers-of-two"] {
        assert_eq!(packs.iter().filter(|x| *x == p).count(), 3);
    }
    // Pinned by the seed.
    assert_eq!(start(11, Some(3)).order(), run.order());
    let distinct: std::collections::BTreeSet<Vec<String>> = (0..12)
        .map(|s| {
            start(s, Some(3))
                .order()
                .iter()
                .map(|t| t.as_str().to_owned())
                .collect()
        })
        .collect();
    assert!(distinct.len() > 1);
    // Without a cap every task of every pack is in.
    let all = start(5, None);
    let total: usize = groups(AssessmentKind::QuickCheck)
        .iter()
        .map(Vec::len)
        .sum();
    assert_eq!(all.order().len(), total);
}

#[test]
fn mixed_check_keeps_the_exam_rules() {
    let mut run = start(3, Some(2));
    assert_eq!(run.request_help(), Err(AssessmentError::HelpLocked));
    assert_eq!(run.result().map(|_| ()), Err(AssessmentError::NotFinished));
    let view = run.current().expect("first item");
    assert!(view.source.is_some(), "the view names the item's pack");
    let text = serde_json::to_string(&view).expect("json");
    assert!(!text.contains("\"expected\""), "no key in the view");
    // Answer every item with its own key (taken from a mixed_items copy by id and pack).
    let groups = groups(AssessmentKind::QuickCheck);
    while let Some(v) = run.current() {
        let order = run.order();
        let id = order[v.index];
        let src = run.sources()[v.index].cloned().expect("source");
        let item = groups
            .iter()
            .flatten()
            .find(|i| &i.id == id && i.source.as_ref() == Some(&src))
            .expect("item");
        let answer = item.expected.solution();
        run.submit(answer).expect("answered");
        // Snapshot round trip at every step resumes in the same place.
        let back: AssessmentRun =
            serde_json::from_str(&serde_json::to_string(&run).expect("json")).expect("resumes");
        assert_eq!(back, run);
    }
    let result = run.finish(UtcMillis(9)).expect("finished");
    assert_eq!(result.score, result.total);
    assert!(result.items.iter().all(|i| i.source.is_some()));
    assert_eq!(run.request_help(), Ok(()));
}

#[test]
fn delayed_transfer_mix_has_only_produced_answers() {
    let g = groups(AssessmentKind::DelayedTransfer);
    assert!(g.iter().flatten().all(|i| !i.expected.is_guessable()));
    let run = AssessmentRun::start_mixed(
        rid("dt"),
        AssessmentKind::DelayedTransfer,
        g,
        Some(2),
        1,
        UtcMillis(0),
    )
    .expect("transfer mix");
    assert!(run.order().len() >= 2);
    // A choice item slipped into a transfer group is refused.
    let mut bad = groups(AssessmentKind::QuickCheck);
    bad.truncate(1);
    assert!(bad[0].iter().any(|i| i.expected.is_guessable()));
    assert!(matches!(
        AssessmentRun::start_mixed(
            rid("x"),
            AssessmentKind::DelayedTransfer,
            bad,
            None,
            1,
            UtcMillis(0)
        ),
        Err(AssessmentError::GuessableItem { .. })
    ));
}

#[test]
fn malformed_mixes_are_refused() {
    let k = AssessmentKind::QuickCheck;
    let mix = |groups, per| AssessmentRun::start_mixed(rid("m"), k, groups, per, 1, UtcMillis(0));
    assert_eq!(
        mix(Vec::new(), None).map(|_| ()),
        Err(AssessmentError::NoItems)
    );
    assert_eq!(
        mix(vec![Vec::new()], None).map(|_| ()),
        Err(AssessmentError::NoItems)
    );
    let sine = mixed_items(&load("sine"), k);
    assert!(matches!(
        mix(vec![sine.clone(), sine.clone()], None),
        Err(AssessmentError::InvalidMix { .. })
    ));
    assert!(matches!(
        mix(vec![sine.clone()], Some(0)),
        Err(AssessmentError::InvalidMix { .. })
    ));
    let untagged = atlas_core::assessment::items_from_pack(&load("ohm"));
    assert!(matches!(
        mix(vec![untagged], None),
        Err(AssessmentError::InvalidMix { .. })
    ));
    let mut mixed = sine.clone();
    mixed.extend(mixed_items(&load("ohm"), k));
    assert!(matches!(
        mix(vec![mixed], None),
        Err(AssessmentError::InvalidMix { .. })
    ));
    // One pack alone is a valid (if small) mix.
    assert!(mix(vec![sine], Some(2)).is_ok());
}
