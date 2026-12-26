// The moving pictures of Start, Plan and the lab come to rest by themselves: without acceleration
// each frame of a small picture draws the whole window again, for as long as the screen is open.

/** One turn of a picture, in ms: 2π of its phase. */
export const TURN = 2 * Math.PI * 650
/** The picture stands still after this: one and a half turns, then one turn that slows down. */
export const REST = 2.5 * TURN

/** The phase of a picture that has played for `ms`. It ends where it began, so it stops on the
 * frame a still picture shows and goes on from there without a jump. */
export function phaseAt(ms: number): number {
  const slow = Math.min(1, Math.max(0, ms / TURN - 1.5))
  const turns = Math.min(1.5, Math.max(0, ms) / TURN) + slow - (slow * slow) / 2
  return 1 + turns * 2 * Math.PI
}
