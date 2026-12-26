# Built-in lessons

A lesson is one page: a live model that stays in view and a text beside it that drives the model (D-122). The model teaches and is never graded. The tasks are an ordinary schema-2 pack ([packs.md](packs.md)) that only `atlas-core` grades, so Review, checks and the map work with them as with any other task.

Two finished examples: `gradient-descent` (AI) and `derivative` (mathematics). Copy the closer one.

Open a lesson: `pnpm dev`, then `/?route=course/<id>`.

## A new lesson, `<id>`

| What | Where |
|---|---|
| Tasks in English | `packs/lessons/<id>.json`, pack id `atlas.<id>` |
| Pack in both hosts | one line in `packs/builtin.rs`, under the comment with its id |
| Everything else | the folder `ui/src/lib/lessons/<id>/` |
| Listing | one entry in `ui/src/lib/lessons/registry.ts`, under the comment with its id |
| Subject in the core | the id in `Subject::of_topic` (`crates/core/src/places.rs`), the same subject as in the registry |

Nothing else in the app changes. The folder:

| File | Holds |
|---|---|
| `index.ts` | `defineLesson({ sections, text, createModel, view })`: the order of sections and the tasks after each |
| `text.en.ts`, `text.<language>.ts` | `LessonText`: opening, sections, limits, use, the sentence to keep, next lesson |
| `words.ts` | words drawn on the model and spoken for it, by language (`satisfies PerLanguage<Words>`) |
| `math.ts` | formulas of the model, pure |
| `model.svelte.ts` | a class with `$state` that implements `LessonModel` |
| `Model.svelte` | the drawing: one component per picture, plus the controls |
| `pack.<language>.ts` | `PackText`: the texts of the pack in that language by task, version, option key and misconception tag |
| `checks.ts` | `Checks`: every answer worked out again from the situation, never read from the pack |

English is always there; a new lesson is written in English and Russian. The interface has more languages (`ui/src/lib/i18n/languages.ts`), and a lesson without a text for the chosen one is shown whole in English: title, page, model and tasks. To add a language, write the files, name them in `registry.ts` and add the words. The seven packs older than this series have their texts in `ready.<language>.ts`, in every language.

`rev` in `pack.<language>.ts` equals `rev` of the pack. When a published pack changes, raise both: with different numbers the learner sees English. `translate.ts` is the only place that puts the translated texts in, around the content port; do not translate tasks in screens.

After a change of a pack rebuild the core for the browser: `bash automation/build-wasm.sh`.

## The model

```ts
interface LessonModel<R> {
  show(scene: string): void          // a section came into view, or START: take its state
  readonly done: boolean             // the goal of this scene is met
  guess(option?: R): { reply: R; values?: Record<string, string> }
  stop(): void                       // the page is left
}
```

- A scene has the id of its section. `show` puts everything back to the beginning of that scene; the page remembers which goals were met.
- `done` becomes true only through something the learner did, and only when it is really so.
- `guess` answers the prediction and shows what happens. `values` fill `{name}` in the reply.
- Keep one drawing through the lesson when you can and move it from scene to scene with `Morph`. A new drawing is for a new idea.

### The kit, `ui/src/lib/lessons/kit/`

| Part | For |
|---|---|
| `Plot` | the drawing area, one unit per pixel, `children(box)`; `controls` keeps its foot free for a slider or a button |
| `View` (`view.ts`) | world to pixels and back (`sx sy ix iy`), `path(f)`; `equal` when angles matter |
| `Axes` | hairlines, numbers, names; `clear` leaves out numbers where the scene writes its own |
| `Line` | a curve, a segment or an arrow in a tone; `dashed`, `faint` |
| `Label` | words in place, with the ground around the letters; `within` keeps them inside, `grounded` over a filled ground |
| `Handle` | the point the learner drags. It is a slider for the keyboard: arrows, Shift, Page, Home, End, Enter to let go |
| `Dial` | a named slider under the drawing (add `veiled` to `.model-controls` when lines run below it) |
| `Readout` | the one number that matters now; `below` under the name of an axis, `at` elsewhere along the top |
| `Spoken` | the state in one sentence for a screen reader, said after a pause |
| `Glide`, `Play`, `Morph` (`motion.svelte.ts`) | a number that glides, a run of steps, a curve that turns into another; all obey reduced motion |
| `num`, `short` (`format.ts`) | numbers in the language on screen |

`tone` is the colour of meaning: 1, 2, 3 or `ink`. In the text the same thing is `[[1:words]]`, in a formula `\hl{1}{…}`. One colour is one thing for the whole lesson.

## The page around it

- Wide: text left, model right. Up to 1099 px: the model on top, sticky, 250 to 400 px high. A low window (a phone on its side, 200% zoom) has two columns again.
- The goal line closes its ring when `done` is true. From it the keyboard goes to the model with Enter and comes back with Escape.
- A task takes one guided session, `s-<id>.<task>.guided`. A miss or an opened solution comes back tomorrow with other values (D-113).

## How to write one

1. **Begin with a puzzle.** Something the learner can guess and will want to know. No definition before the guess.
2. **Three to five sections, 40 to 90 words each.** One idea, one formula at most, one thing to do. The goal's `done` line adds a thought; it does not repeat the text or praise.
3. **The model shows it first.** Text says what to look at and why it is so.
4. **Do not promise more than is true.** `limits` says where the picture is wrong; `uses` is one concrete case, not a list of fields.
5. **`keep` is one sentence** of at most 32 words that would still help in a month.
6. **Write each language as an original.** Say every sentence aloud. Russian: «ты», minus as `−`, decimal comma, «ошибка» rather than a borrowed word when both are clear. No long dashes, exclamation marks, praise or officialese in either.

Tasks, 5 to 7, each after the section it needs:

- The task and 1 to 4 variants with other values. Lessons and exams use the first version, Review the others: no version may depend on one seen before.
- Not in the text: no answer can be copied from the page, from the model or from another task.
- Different kinds: compute, predict, find the wrong line, choose the reason, carry it over to another field.
- Every wrong option and every likely wrong number has its own misconception, and the repair speaks about that very mistake without giving the answer away.
- Options are alike in length and form, and the right one is not always in the same place.
- The hint names the rule to use. It is also the explanation after a check.
- Prompts are plain text: `t²`, `−3`, `f(x)`. `\n` starts a new line.

## Before it is ready

`lessons.test.ts` checks every lesson in the registry: answers against `checks.ts`, every language it names complete, the same numbers in prompts and options, a repair for every wrong option, marks, lengths and tone. `models.test.ts` opens every section of every model; the goals of yours and the numbers of its texts go into `<id>/model.test.ts`.

By hand, in every language it has and in one it has not, at 1440, 393 and 360 px, in both themes:

- [ ] Every goal can be reached by hand and with the keyboard alone.
- [ ] No words lie on a line, on each other or outside the drawing: at the start, at both ends of every handle and slider, and after the goal.
- [ ] Nothing in the drawing or the controls moves when a number gets longer or a counter appears.
- [ ] A wrong answer gets its own repair; the right one is accepted in the form a learner would type.
- [ ] With reduced motion every state is still understandable.
- [ ] The console is empty and nothing scrolls sideways.

## Commands

Inside `nix develop`:

```sh
cargo run -q -p atlas-core --example validate_pack -- packs/lessons/<id>.json
bash automation/build-wasm.sh
cd ui
pnpm vitest run src/lib/lessons src/screens/course src/lint
pnpm check
```
