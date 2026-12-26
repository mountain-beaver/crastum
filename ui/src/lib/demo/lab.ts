// Lab demo fixtures (owned by the lab screen agent): the controls of the solids lab. The
// prediction question, its options and its grading are the core's (`atlas.solids`, task
// `predict-cone`, stage 04); the measurements come from `labReading`. Ranges follow reference/DESIGN.md "Scene invariants": radius 1–5 cm,
// height 2–9 cm, slice fraction 0–1 of the height (shown as a percentage).

export interface LabRange {
  min: number
  max: number
  step: number
  start: number
}

export interface LabContent {
  radius: LabRange
  height: LabRange
  /** Slice height as a percentage of the solid's height. */
  slice: LabRange
  /** Slice positions (%) listed in the data table next to the current one. */
  tablePoints: readonly number[]
}

export const lab: LabContent = {
  radius: { min: 1, max: 5, step: 0.5, start: 3 },
  height: { min: 2, max: 9, step: 0.5, start: 6 },
  slice: { min: 0, max: 100, step: 5, start: 50 },
  tablePoints: [0, 25, 50, 75, 100],
}
