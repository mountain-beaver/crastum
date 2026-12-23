//! The core's FSRS-6 against the reference implementation, the `fsrs` crate 7.0.0
//! (open-spaced-repetition) in FSRS-6 mode (`FSRS::new(&FSRS6_DEFAULT_PARAMETERS)`; its
//! `FSRS::default()` is FSRS-7 since 7.0): default parameters,
//! first reviews, and every rating after a grid of memory states and elapsed days. The
//! reference computes in `f32`, the core in `f64`, so values agree to a relative 10⁻³;
//! rounded intervals agree exactly except where the reference's value lies within that
//! tolerance of a half day.

use atlas_core::review::Memory;
use atlas_core::schedule::{FSRS6_DEFAULT_WEIGHTS, Fsrs};
use fsrs::{FSRS, FSRS6_DEFAULT_PARAMETERS, MemoryState};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-3 * a.abs().max(b.abs()).max(1.0)
}

fn rounded_interval_agrees(core: u32, reference: f32) -> bool {
    let r = f64::from(reference);
    let near_half = (r.fract() - 0.5).abs() < 1e-3 * r.max(1.0);
    near_half || core == (r.round().max(1.0) as u32).min(36_500)
}

#[test]
fn default_parameters_are_the_fsrs6_defaults() {
    for (core, reference) in FSRS6_DEFAULT_WEIGHTS.iter().zip(FSRS6_DEFAULT_PARAMETERS) {
        assert!(
            (core - f64::from(reference)).abs() < 1e-6,
            "{core} vs {reference}"
        );
    }
}

#[test]
fn first_reviews_match_the_reference() {
    let core = Fsrs::default();
    let reference = FSRS::new(&FSRS6_DEFAULT_PARAMETERS).expect("FSRS-6 model");
    let next = reference.next_states(None, 0.9, 0).expect("reference");
    for (r, item) in [
        (1u8, next.again),
        (2, next.hard),
        (3, next.good),
        (4, next.easy),
    ] {
        let m = core.initial(r);
        assert!(
            close(m.stability, f64::from(item.memory.stability)),
            "S0({r})"
        );
        assert!(
            close(m.difficulty, f64::from(item.memory.difficulty)),
            "D0({r})"
        );
        assert!(rounded_interval_agrees(
            core.interval_days(m.stability),
            item.interval
        ));
    }
}

#[test]
fn every_step_matches_the_reference_on_a_grid() {
    let core = Fsrs::default();
    let reference = FSRS::new(&FSRS6_DEFAULT_PARAMETERS).expect("FSRS-6 model");
    let mut checked = 0;
    for &s in &[
        0.0001f32, 0.05, 0.5, 1.0, 2.3065, 7.0, 30.0, 180.0, 1200.0, 36_500.0,
    ] {
        for &d in &[1.0f32, 2.5, 5.0, 7.5, 10.0] {
            for &days in &[0u32, 1, 2, 3, 7, 30, 100, 365, 3000] {
                let state = MemoryState {
                    stability: s,
                    difficulty: d,
                    stability_fast: s,
                };
                let next = reference
                    .next_states(Some(state), 0.9, days)
                    .expect("reference");
                let m = Memory {
                    stability: f64::from(s),
                    difficulty: f64::from(d),
                };
                for (r, item) in [
                    (1u8, next.again),
                    (2, next.hard),
                    (3, next.good),
                    (4, next.easy),
                ] {
                    let got = core.step(m, days, r);
                    let want = item.memory;
                    assert!(
                        close(got.stability, f64::from(want.stability)),
                        "S after rating {r}, S={s}, D={d}, days={days}: {} vs {}",
                        got.stability,
                        want.stability
                    );
                    assert!(
                        close(got.difficulty, f64::from(want.difficulty)),
                        "D after rating {r}, S={s}, D={d}, days={days}: {} vs {}",
                        got.difficulty,
                        want.difficulty
                    );
                    assert!(
                        rounded_interval_agrees(core.interval_days(got.stability), item.interval),
                        "interval after rating {r}, S={s}, D={d}, days={days}"
                    );
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 10 * 5 * 9 * 4);
}
