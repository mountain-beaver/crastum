//! The runner with an in-process adapter: one terminal event, validation by the core
//! (a model cannot mark a wrong answer right), consent at send time, exam restriction,
//! the event gate against outdated responses, slots and the cost meter.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use atlas_core::model::Mode;
use atlas_tutor::adapters::{
    Adapter, AdapterError, BoxFuture, Cancel, Collector, EventBody, EventGate, Outcome, StopReason,
    TutorEvent,
};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, ConsentError, Destination, Limits, PrepareError, ProviderKind,
    approve, prepare,
};
use atlas_tutor::meter::{Cost, Meter, PRICE_TABLE_DATE, UnknownCost, Usage};
use atlas_tutor::policy::Activity;
use atlas_tutor::registry::{Registry, SkillId};
use atlas_tutor::slots::{ModelSlots, NetworkLabel, Slot, SlotError, network_label};
use common::*;

struct Mock {
    dest: Destination,
    pieces: Vec<String>,
    delay_ms: u64,
    usage: Usage,
    stop: StopReason,
    calls: AtomicUsize,
}

impl Mock {
    fn new(dest: Destination, reply: &str) -> Mock {
        Mock {
            dest,
            pieces: reply
                .chars()
                .collect::<Vec<_>>()
                .chunks(16)
                .map(|c| c.iter().collect())
                .collect(),
            delay_ms: 0,
            usage: Usage {
                input_tokens: Some(1000),
                output_tokens: Some(100),
                ..Usage::default()
            },
            stop: StopReason::End,
            calls: AtomicUsize::new(0),
        }
    }
}

impl Adapter for Mock {
    fn destination(&self) -> &Destination {
        &self.dest
    }
    fn send<'a>(
        &'a self,
        _req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            for p in &self.pieces {
                if self.delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
                }
                out.push(p)?;
            }
            Ok((self.usage, self.stop.clone()))
        })
    }
}

fn api() -> Destination {
    dest(
        ProviderKind::Anthropic,
        "https://api.anthropic.com",
        "claude-haiku-5-5",
    )
}

#[tokio::test]
async fn valid_run_has_one_terminal_event_and_a_dated_estimate() {
    let m = Mock::new(api(), HINT_REPLY);
    let req = approved(api(), Limits::ORDINARY, "req-1");
    let (r, ev) = run_collect(&m, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e.body, EventBody::Done { .. }))
            .count(),
        1
    );
    let Cost::Estimated {
        usd,
        table_date,
        source,
    } = r.record.cost
    else {
        panic!("{:?}", r.record.cost)
    };
    // 1000 input at $0.10/MTok + 100 output at $0.50/MTok.
    assert!((usd - 0.00015).abs() < 1e-12, "{usd}");
    assert_eq!(table_date, PRICE_TABLE_DATE);
    assert!(source.starts_with("https://"));
}

#[tokio::test]
async fn a_model_cannot_mark_a_wrong_answer_right() {
    // Reveals the hidden answer on the first hint and skips hint levels.
    let bad = r#"{"type":"hint","payload":{"level":"solution","text":"Correct, the vertex is (2, 0)."},"references":["task-1"]}"#;
    let m = Mock::new(api(), bad);
    let (r, _) = run_collect(
        &m,
        &approved(api(), Limits::ORDINARY, "req-2"),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Invalid { .. }),
        "{:?}",
        r.outcome
    );
    // A refusal is a refusal even if text arrived.
    let mut m = Mock::new(api(), HINT_REPLY);
    m.stop = StopReason::Refusal;
    let (r, _) = run_collect(
        &m,
        &approved(api(), Limits::ORDINARY, "req-3"),
        &Cancel::new(),
    )
    .await;
    assert_eq!(r.outcome, Outcome::Refused);
}

#[tokio::test]
async fn consent_is_bound_to_the_exact_payload_and_destination() {
    let reg = Registry::builtin();
    let act = Activity::Task(Mode::Guided);
    let p = prepare(
        &reg,
        "req-4",
        SkillId::Hint,
        act,
        &hint_ctx(),
        api(),
        Limits::ORDINARY,
        None,
    )
    .unwrap();
    let edited = p.with_user_text(format!("{} ", p.payload().user));
    assert_ne!(edited.digest(), p.digest());
    // Approving the preview, then sending the edited text: refused.
    let stale = Approval {
        digest: p.digest().to_string(),
    };
    assert_eq!(
        approve(edited.clone(), &stale).unwrap_err(),
        ConsentError::DigestMismatch
    );
    // Another limit or destination changes the digest too.
    let other = p
        .with_destination(dest(
            ProviderKind::Anthropic,
            "https://api.anthropic.com",
            "claude-opus-5-5",
        ))
        .unwrap();
    assert_ne!(other.digest(), p.digest());
    assert!(approve(other, &stale).is_err());
    // The matching approval goes through, and the adapter is asked once.
    let ok = approve(p, &stale).unwrap();
    let m = Mock::new(api(), HINT_REPLY);
    let (r, _) = run_collect(&m, &ok, &Cancel::new()).await;
    assert!(matches!(r.outcome, Outcome::Valid { .. }));
    assert_eq!(m.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn exam_never_reaches_an_adapter() {
    let reg = Registry::builtin();
    for &skill in SkillId::ALL {
        let r = prepare(
            &reg,
            "req-5",
            skill,
            Activity::Assessment,
            &hint_ctx(),
            api(),
            Limits::ORDINARY,
            None,
        );
        assert!(matches!(r, Err(PrepareError::Blocked(_))), "{skill:?}");
        let r = prepare(
            &reg,
            "req-5",
            skill,
            Activity::Task(Mode::Exam),
            &hint_ctx(),
            api(),
            Limits::ORDINARY,
            None,
        );
        assert!(
            matches!(r, Err(PrepareError::Blocked(_))),
            "{skill:?} in exam mode"
        );
    }
}

#[tokio::test]
async fn cancel_before_and_during_a_run() {
    let mut m = Mock::new(api(), HINT_REPLY);
    m.delay_ms = 100;
    let cancel = Cancel::new();
    cancel.cancel();
    let (r, ev) = run_collect(&m, &approved(api(), Limits::ORDINARY, "req-6"), &cancel).await;
    assert_eq!(r.outcome, Outcome::Cancelled);
    assert_eq!(ev.len(), 1);
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::NoUsage
        }
    );
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        c2.cancel();
    });
    let (r, ev) = run_collect(&m, &approved(api(), Limits::ORDINARY, "req-7"), &cancel).await;
    assert_eq!(r.outcome, Outcome::Cancelled);
    assert!(matches!(ev.last().unwrap().body, EventBody::Done { .. }));
}

#[tokio::test]
async fn the_gate_drops_outdated_and_late_events() {
    let m = Mock::new(api(), HINT_REPLY);
    let (_, old) = run_collect(
        &m,
        &approved(api(), Limits::ORDINARY, "req-old"),
        &Cancel::new(),
    )
    .await;
    let (_, new) = run_collect(
        &m,
        &approved(api(), Limits::ORDINARY, "req-new"),
        &Cancel::new(),
    )
    .await;
    let mut gate = EventGate::new();
    gate.start("req-new");
    // The old request's events arrive late and interleaved: none are shown.
    let mut shown = Vec::new();
    for (a, b) in old.iter().zip(new.iter()) {
        for e in [a, b] {
            if gate.accept(e) {
                shown.push(e.clone());
            }
        }
    }
    assert_eq!(shown, new);
    // Nothing after the terminal event, no replay, no gap.
    let late = TutorEvent {
        request_id: "req-new".into(),
        seq: new.len() as u64 + 1,
        body: EventBody::Delta {
            text: "late".into(),
        },
    };
    assert!(!gate.accept(&late));
    let mut gate = EventGate::new();
    gate.start("req-new");
    assert!(!gate.accept(&new[1]), "out of order");
    assert!(gate.accept(&new[0]));
    assert!(!gate.accept(&new[0]), "replayed");
}

#[tokio::test]
async fn meter_totals_and_log_lines_hold_no_text_or_key() {
    let mut meter = Meter::default();
    let m = Mock::new(api(), HINT_REPLY);
    let req = approved(api(), Limits::ORDINARY, "req-8");
    let (r, _) = run_collect(&m, &req, &Cancel::new()).await;
    meter.record(r.record);
    let custom = dest(
        ProviderKind::OpenAiCompatible,
        "https://gateway.example.org/v1",
        "x",
    );
    let m = Mock::new(custom.clone(), HINT_REPLY);
    let (r, _) = run_collect(
        &m,
        &approved(custom, Limits::ORDINARY, "req-9"),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::CustomEndpoint
        }
    );
    meter.record(r.record);
    let t = meter.totals();
    assert_eq!(
        (
            t.requests,
            t.input_tokens,
            t.output_tokens,
            t.unknown_cost_requests
        ),
        (2, 2000, 200, 1)
    );
    assert!((t.estimated_usd - 0.00015).abs() < 1e-12);
    for line in meter.log_lines() {
        println!("meter: {line}");
        assert!(
            !line.contains("lowest point") && !line.contains("hint\",\"payload"),
            "payload text in the log"
        );
        assert!(!line.contains(&req.payload().system[..40]));
        assert!(!line.contains(CANARY_KEY));
    }
}

#[test]
fn slots_route_by_skill_and_never_fall_back() {
    let mut slots = ModelSlots::default();
    assert_eq!(
        slots.destination_for(SkillId::Hint, false),
        Err(SlotError::Unbound { slot: Slot::Cheap })
    );
    // No model: a hint comes from the local tutor, a lesson is unavailable.
    assert_eq!(network_label(SkillId::Hint, &slots), NetworkLabel::OnDevice);
    assert_eq!(
        network_label(SkillId::Lesson, &slots),
        NetworkLabel::Unavailable
    );
    slots.bind(Slot::Strong, api()).unwrap();
    // A cheap-slot skill does not silently use the strong model.
    assert!(slots.destination_for(SkillId::Hint, false).is_err());
    slots
        .bind(
            Slot::Cheap,
            dest(ProviderKind::Ollama, "http://127.0.0.1:11434", "qwen2.5:7b"),
        )
        .unwrap();
    assert!(matches!(
        network_label(SkillId::Hint, &slots),
        NetworkLabel::ThisComputer { .. }
    ));
    assert!(
        slots
            .bind(
                Slot::Vision,
                dest(ProviderKind::Ollama, "http://example.org", "m")
            )
            .is_err()
    );
}
