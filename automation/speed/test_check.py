"""python3 -m unittest discover -s automation/speed: what fails a run and what --update keeps."""
import unittest

import check


def base(**values):
    return {name.replace("__", "."): check.entry(name.replace("__", "."), v, "ci") for name, v in values.items()}


def run(old, **now):
    values = {name.replace("__", "."): (v, "ci") for name, v in now.items()}
    rows, missing = check.compare(old, values, {"ci"})
    return check.exit_code(rows, missing, None)


class Verdicts(unittest.TestCase):
    def test_a_title_written_on_every_step_fails(self):
        self.assertEqual(run(base(web__slider60__title=0), web__slider60__title=120), 1)

    def test_within_the_tolerance_passes(self):
        self.assertEqual(run(base(store__open__allocs=200_000), store__open__allocs=205_000), 0)

    def test_fewer_frames_are_worse(self):
        self.assertEqual(run(base(slider__fps=60), slider__fps=30), 1)

    def test_a_baseline_that_does_not_cover_the_run_is_broken(self):
        self.assertEqual(run(base(size__wasm__bytes=10), size__wasm__bytes=10, size__app_js__bytes=1), 2)
        self.assertEqual(run(base(size__wasm__bytes=10, size__app_js__bytes=1), size__wasm__bytes=10), 2)

    def test_refused_timings_are_busy_and_a_regression_still_wins(self):
        self.assertEqual(check.exit_code([], [], "load 9"), 75)
        self.assertEqual(check.exit_code([("n", "ci", None, 1, "WORSE")], [], "load 9"), 1)


class Update(unittest.TestCase):
    def test_replaces_the_measured_profile_and_keeps_hand_tolerances(self):
        old = base(size__wasm__bytes=100, size__gone__bytes=1)
        old["size.wasm.bytes"]["tolerance"] = 0.5
        old["slider.fps"] = check.entry("slider.fps", 60, "local")
        new = check.updated(old, {"size.wasm.bytes": (80, "ci")}, {"ci"})
        self.assertEqual(sorted(new), ["size.wasm.bytes", "slider.fps"])
        self.assertEqual((new["size.wasm.bytes"]["value"], new["size.wasm.bytes"]["tolerance"]), (80, 0.5))


if __name__ == "__main__":
    unittest.main()
