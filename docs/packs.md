# Lesson packs (schema 2)

A pack is one JSON file: a small set of tasks on one topic, a prerequisite graph and the goals a learner works towards. Pack authors and the stage 05b model that drafts packs for any topic write the same format. `atlas-core` accepts a pack only if every task has a machine-checkable answer, the graph is acyclic with every goal reachable, every scene has a bounded kind, bounded parameters and a non-visual table, and every source reference resolves (D-61).

Check a pack (exit 0 valid, 1 invalid; one JSON report per file):

```sh
cargo run -q -p atlas-core --example validate_pack -- packs/my-pack.json
cargo run -q -p atlas-core --example validate_pack -- --codes   # every issue code
```

A report lists **every** problem at once, each with a stable `code`, a JSON Pointer `path` (RFC 6901, `""` is the whole document) and an English `message`:

```json
{"valid":false,"schema":2,"digest":null,"problems":[
  {"code":"unknown_key","path":"/tasks/0/answer/correct","message":"key \"c\" names no option"}]}
```

For a model-repair loop, send back the failing `code` and `path` with the rule from the table at the end, and ask for a corrected pack. Built-in packs live in `packs/*.json`; packs as a model might get them wrong, with their expected codes, in `packs/fixtures/invalid/`.

## Schema

Pack:

| Field | Type | Rule |
|---|---|---|
| `schema` | `2` | Checked first. Schema 1 (the stage 01 reference format) still parses. |
| `id` | id | 1–64 characters of `A-Z a-z 0-9 . _ -`. |
| `rev` | integer | 1 … 2³² − 1. A changed pack needs a new revision (same id and rev with another digest is refused by the catalog). For a built-in pack keep the old body too: see [Changing a built-in pack](#changing-a-built-in-pack). |
| `locale` | string | BCP 47 primary tag, `en` or `en-GB` style. |
| `title` | text | 1–120 characters. |
| `goals` | ids | 1+ task ids, no duplicates. What the pack teaches; every other task must lead to one. |
| `sources` | list, optional | Up to 32 `{id, title, excerpts: [{id, text, location}]}`. Excerpt ids are unique across the pack. |
| `tasks` | list | 1–100 tasks. Any order. |

Task:

| Field | Type | Rule |
|---|---|---|
| `id` | id | Unique in the pack. |
| `title`, `prompt`, `hint` | text | 1–120 characters for the title, 1–2000 for prompt and hint. Text is plain: no control characters; never HTML. |
| `requires` | ids, optional | Up to 16 prerequisite task ids; no self, no duplicates, no cycles. |
| `scene` | object, optional | See [Scenes](#scenes). |
| `answer` | object | **Required.** The answer contract, see [Answer kinds](#answer-kinds). |
| `misconceptions` | list, optional | Up to 8 `{tag, repair, answers?}`. `tag` is an id, unique per task; `repair` is the text shown when a learner's wrong answer matches; `answers` (up to 8) are wrong answers in the compact form below, each must be gradable by the contract and graded wrong. |
| `sources` | list, optional | Up to 8 `{excerpt, location?}`: an excerpt id from `sources`, and optionally a narrower location inside it. |

Location: `{"pages": [first, last]}`, `{"lines": [first, last]}` (1 … 1 000 000, first ≤ last) or `{"section": "text"}`. A task location must lie inside the excerpt's location of the same kind.

Unknown fields are refused everywhere (`unknown_field`), so there is no place for script, HTML, URLs or styling. Numbers are bounded: magnitudes up to 10¹², range ends (`x`, `y`, variable domains) within ±10⁶, relative tolerances up to 1. The whole file is at most 512 KiB and 16 levels deep; at most 500 issues are reported.

## Changing a built-in pack

History (sessions, review answers) stays pinned to the revision it was made with, and a built-in pack never travels in a sync or comes unknown from a backup. So before a published built-in pack changes:

1. Copy its old body, byte for byte, to `packs/retired/<name>.r<rev>.json` and add it to `packs/retired.rs`. Never edit or remove such a file. Without it a new device refuses the learner's backup and leaves their synced cards waiting for ever.
2. Raise `rev` in the pack and in every `pack.<language>.ts` or `ready.<language>.ts`, and name the old revision in `EARLIER` of `ui/src/lib/lessons/translate.ts` if its first versions read the same.
3. Never remove or rename a task id: a review card is keyed by pack and task, not by revision.

`crates/store/tests/pack_update.rs` checks this.

## Answer kinds

Each `answer` has a `kind`. The compact form is how a misconception lists a wrong answer.

| Kind | Contract | Correct when | Compact wrong answer |
|---|---|---|---|
| `numeric` | `value`, `abs_tol` (default 0), `rel_tol` (default 0), `unit` (optional, ≤ 16 chars) | `|given − value| ≤ max(abs_tol, rel_tol·|value|)` | number |
| `integer` | `value` (whole, \|v\| ≤ 2⁵³) | equal | integer |
| `boolean` | `value` | equal | `true` / `false` |
| `choice` | `options: [{key, text}]` (2–12), `correct`: a key | same key | key |
| `multi_select` | `options`, `correct: [keys]` (1+) | same set of keys | list of keys |
| `sequence` | `items: [{key, text}]` (2–12), `order`: every key once | same order | list of keys |
| `expression` | `expr`, `vars: {name: [min, max]}` (1–3), `samples` (4–64, default 16), `abs_tol` (default 10⁻⁶), `rel_tol` | agrees with `expr` at the seeded sample points where `expr` is defined | expression text |
| `text` | `accept` (1–8 texts), `alt` (0–8, default none), `say` (what to write, up to 160 characters, never holds an accepted answer), optional `lang` (BCP 47), `case_sensitive` (default false) | equals an accepted text after normalizing spaces, quotes, dashes, a final `.!?`, `ё` and, unless `case_sensitive`, case | text, up to 200 characters |
| `scene` | `goal`: parameters of the task's model scene | equivalent scene state (0° = 360°) | parameter list |

Variants. A task of schema 2 may carry `variants`: up to 4 more versions `{prompt, hint, answer, misconceptions?}` of the same skill with the same answer kind, checked by the same rules; two versions with the same prompt are refused. Version 0 is the task itself. A review shows the version after the one used last (`atlas_core::memory::next_variant`) and grades the answer against it; a lesson uses version 0. A view only says `varies: true`.

Option keys are ids, unique within the list. The learner submits `{"kind":"numeric","value":3}`, `{"kind":"choice","key":"b"}`, `{"kind":"multi_select","keys":["a","c"]}`, `{"kind":"sequence","keys":[…]}`, `{"kind":"expression","text":"2x+1"}` or `{"kind":"<scene kind>","values":[…]}`; views and input specs never contain the key, the order or the expected value.

**What a learner writes.** A host reads a submitted answer once (`Expected::read`), records what was read and grades that; keys, catalogued wrong answers and records made earlier are graded as written, so their verdicts do not change. A number field sends its text (`{"kind":"integer","text":"100 000"}`), and the record holds the value.

- Numbers: digits may be grouped in threes by a space (also no-break or thin) or an apostrophe; a decimal comma is a decimal point. `1.000` and `100,000` (one mark, three digits after it, one to three before it, no leading 0) have two readings and are never graded: the learner is asked to write them another way (`not_asked`, `separator`), whatever the key is. A field without a readable number is `not_asked` `number` or `whole`.
- Expressions: `π`, superscripts (`x²`, `2ⁿ`), `× · ∙`, `− –`, `÷` and `:`, a decimal comma, grouped digits and a leading `y =` or `f(x) =` (a letter that is not a variable) are rewritten into the grammar below. The rules for two readings apply. Two numbers side by side (`2 1/2`) are refused.
- Text: an accepted answer wins as typed. Otherwise punctuation around it (`, ; : . ! ?`, quotes, `¿ ¡`) is set aside, but not a mark glued to the front of a word (`!x`, `.5`) or a lone apostrophe. In a prompt with one gap, words repeated from directly beside the gap are set aside when the rest is an accepted answer. A name from a program (`StopIteration`) in another case is `not_asked` `case`.

Expressions use a small grammar, parsed by the core and never evaluated as code: numbers (`2`, `0.5`, `1e-3`), declared variables, `pi`, `e`, `+ - * / ^`, parentheses, implicit multiplication (`2x`, `3(x+1)`), and `sin cos tan sqrt abs exp ln`. Everything else is refused: `;`, quotes, `[`, `{`, `=`, `,`, `.` member access and any other name. At most 200 characters, 128 nodes and 24 levels of nesting. Variable names: 1–8 letters, digits or `_`, starting with a letter, not a reserved name. The contract's expression must be defined on at least half of its sample points. Sample points come from a fixed seed, so every host grades the same way.

## Scenes

`scene.kind` is one of a closed set. Every scene carries a `table` `{caption, columns, rows}`: the non-visual equivalent, read by screen readers and used when the drawing is unavailable.

| Kind | Fields | Table |
|---|---|---|
| `unit_circle` | `params: [angle_deg]` 0…360 | `angle → sine`, recomputed |
| `vertex_form` | `params: [a2, h, k]`, y = (a2/2)(x − h)² + k; a2 −6…6, h and k −3…3 | `x → y`, recomputed |
| `line` | `params: [m2, b]`, y = (m2/2)x + b; −6…6 and −3…3 | `x → y`, recomputed |
| `harmonic` | `params: [phase_deg]` 0…360 | `phase → displacement / amplitude`, recomputed |
| `ohm` | `params: [volts]` 0…16 across 4 Ω | `volts → amperes`, recomputed |
| `halving` | `params: [steps]` 0…6, 64 items | `steps → items left`, recomputed |
| `powers_of_two` | `params: [n]` 0…6 | `n → 2ⁿ`, recomputed |
| `function_plot` | `expr` in `x` (the grammar above), `x: [min, max]`, `y: [min, max]` | `x → y`, recomputed, x inside the range |
| `table_only` | none | any 1–6 columns of numbers or text (≤ 80 chars per cell) |
| `solid` | `shape: "cylinder"\|"cone"`, `radius_cm` 1…5, `height_cm` 2…9 (stage 04, the solids lab) | `slice height % (0…100) → slice area / π cm²`, recomputed |

Tables have 1–50 rows. For every kind except `table_only` the table has exactly two numeric columns, and each row is recomputed by the core: a value off by more than 10⁻³ (absolute or relative, so three decimals are fine) is `table_mismatch`. A `scene` answer needs a model scene (not `function_plot` or `table_only`) of the same kind; its goal must differ from the start. A `function_plot` must not draw the answer of the task's expression contract (`scene_reveals_answer`); a `solid` table must not list a numeric answer of its task (`scene_reveals_answer` at `/tasks/i/scene/table`). A `solid` scene cannot be the target of a `scene` answer. Learner views never receive a plot's `expr`: they get its ranges, 129 sampled points and the table.

## Full example

```json
{
  "schema": 2,
  "id": "example.ohm",
  "rev": 1,
  "locale": "en",
  "title": "Ohm's law in four steps",
  "goals": ["law-expr", "double-voltage"],
  "sources": [
    {
      "id": "notes",
      "title": "Physics notes, chapter 3",
      "excerpts": [
        { "id": "law", "text": "The current through a resistor is the voltage divided by the resistance: I = U / R.", "location": { "pages": [41, 42] } }
      ]
    }
  ],
  "tasks": [
    {
      "id": "set-current",
      "title": "Set a current",
      "prompt": "The resistor has 4 Ω. Set the voltage so that a current of 2 A flows.",
      "hint": "Each ampere through 4 Ω needs 4 volts.",
      "scene": {
        "kind": "ohm",
        "params": [0],
        "table": { "caption": "Current through the 4 Ω resistor", "columns": ["voltage (V)", "current (A)"], "rows": [[0, 0], [4, 1], [12, 3]] }
      },
      "answer": { "kind": "scene", "goal": [8] },
      "misconceptions": [
        { "tag": "current-equals-voltage", "repair": "The voltage needed is the current times the resistance, not the current itself.", "answers": [[2]] }
      ],
      "sources": [{ "excerpt": "law", "location": { "pages": [41, 41] } }]
    },
    {
      "id": "current",
      "requires": ["set-current"],
      "title": "Compute a current",
      "prompt": "A voltage of 6 V is applied across a 4 Ω resistor. What current flows?",
      "hint": "Current is voltage divided by resistance.",
      "answer": { "kind": "numeric", "value": 1.5, "abs_tol": 0.001, "unit": "A" },
      "misconceptions": [
        { "tag": "multiply-instead-of-divide", "repair": "I = U / R: divide the voltage by the resistance.", "answers": [24] }
      ],
      "sources": [{ "excerpt": "law" }]
    },
    {
      "id": "double-voltage",
      "requires": ["set-current"],
      "title": "Double the voltage",
      "prompt": "The resistance stays the same and the voltage doubles. What happens to the current?",
      "hint": "With a fixed resistance, current is proportional to voltage.",
      "answer": {
        "kind": "choice",
        "options": [
          { "key": "doubles", "text": "It doubles" },
          { "key": "halves", "text": "It halves" },
          { "key": "same", "text": "It stays the same" }
        ],
        "correct": "doubles"
      },
      "misconceptions": [
        { "tag": "inverse-proportion", "repair": "With R fixed, I = U / R grows in step with U.", "answers": ["halves"] }
      ]
    },
    {
      "id": "law-expr",
      "requires": ["current"],
      "title": "Write the law",
      "prompt": "Write the current in amperes as an expression in the voltage U, for a 4 Ω resistor.",
      "hint": "Divide by the resistance.",
      "answer": { "kind": "expression", "expr": "U/4", "vars": { "U": [0, 16] } },
      "misconceptions": [
        { "tag": "multiply-instead-of-divide", "repair": "Divide the voltage by the resistance instead of multiplying.", "answers": ["4U"] }
      ]
    }
  ]
}
```

## Issue codes

Codes are stable: a new rule gets a new code, an existing code keeps its meaning. `cargo run -q -p atlas-core --example validate_pack -- --codes` prints the list; every code of that list belongs here.

Refusals of the whole document (one problem, path `""` unless noted):

| Code | Meaning |
|---|---|
| `too_large` | Over 512 KiB. |
| `too_deep` | Nested deeper than 16 levels. |
| `json_syntax` | Not JSON (the message has line and column). |
| `unsupported_schema` | `schema` is not 1 or 2, or it is 3 and the caller did not ask for schema 3 (path `/schema`). |
| `shape` | Schema 1 only: wrong shape or unknown field. |
| `invalid` | Error tag of a refused pack; each problem in it carries one of the codes below. |

Structure and values:

| Code | Meaning |
|---|---|
| `missing_field` | A required field is absent (path is where it belongs). |
| `unknown_field` | A field the schema does not have. |
| `wrong_type` | Wrong JSON type (for example a number as a string). |
| `too_few_items` / `too_many_items` | A list is outside its bounds (only the first allowed items are checked). |
| `number_out_of_range` | A number is outside its bound (magnitude, tolerance, sample count, revision). |
| `not_an_integer` | A whole number was expected. |
| `range_invalid` | `[min, max]` with min ≥ max (ends outside ±10⁶ are `number_out_of_range`). |
| `invalid_id` | An id, tag or excerpt id does not follow the id rules. |
| `zero_revision` | `rev` is 0. |
| `invalid_locale` | `locale` is not a BCP 47 tag like `en` or `en-GB`. |
| `empty_text` | Title, prompt, hint, caption, option text or repair is blank. |
| `text_too_long` | Text over its limit. |
| `control_character` | Text contains a control character. |
| `too_many_issues` | More than 500 issues; the rest were not reported. |

Tasks and the graph:

| Code | Meaning |
|---|---|
| `no_tasks` / `too_many_tasks` | 0 or more than 100 tasks. |
| `generated_task_count` | Generated profile only: a pack drafted by a model has fewer than 3 or more than 8 tasks (path `/tasks`). Write 3 to 8 tasks. |
| `duplicate_task` | Two tasks share an id. |
| `unknown_prerequisite` | `requires` names no task. |
| `self_prerequisite` | A task requires itself. |
| `duplicate_prerequisite` | The same prerequisite twice. |
| `prerequisite_order` | Schema 1 only: a prerequisite must come earlier in the list. |
| `prerequisite_cycle` | Tasks require each other in a loop (path: `requires` of the first task in the loop). |
| `no_goals` / `unknown_goal` / `duplicate_goal` | `goals` is empty, names no task, or repeats one. |
| `goal_unreachable` | A goal depends on a cycle or a missing task. |
| `orphan_task` | A task that is not a goal and no goal requires, directly or indirectly. |
| `goal_only_guessable` | Generated profile only: a goal and every task it requires, directly or indirectly, can be passed by guessing (true or false, single choice, a multi-select among two options, a sequence of two items). Path: the goal in `/goals`. Give the goal, or one of its prerequisites, a number, a scene, an expression, a longer sequence or a larger multi-select. |

Answers:

| Code | Meaning |
|---|---|
| `answer_missing` | The task has no `answer`. |
| `unknown_answer_kind` | `kind` is not one of the eight kinds (free text, essays and the like cannot be graded). |
| `invalid_key` / `duplicate_key` / `unknown_key` | An option key is not an id, repeats, or `correct`/`order` names no option. |
| `not_a_permutation` | `order` does not list every item exactly once. |
| `invalid_unit` | Empty or over 16 characters. |
| `invalid_variable` | A variable name is reserved or not 1–8 letters, digits or `_`. |
| `expr_undefined_on_domain` | The expression is undefined on more than half of its sample points. |
| `expr_empty`, `expr_too_long`, `expr_forbidden_token`, `expr_unknown_name`, `expr_syntax`, `expr_bad_number`, `expr_too_deep`, `expr_too_complex` | The expression breaks the grammar; the message gives the character offset. Only the leftmost problem of one expression is reported. |
| `misconception_answer_correct` | A catalogued wrong answer is graded correct. |
| `misconception_answer_invalid` | A catalogued wrong answer cannot be graded by the contract (wrong form, unknown key). |
| `duplicate_misconception` | Two misconceptions of one task share a tag. |

Scenes and tables:

| Code | Meaning |
|---|---|
| `unknown_scene` | `scene.kind` is not in the closed set. |
| `scene_arity` | Wrong number of parameters. |
| `param_not_integer` / `param_out_of_range` | A parameter is fractional or outside its domain. |
| `degenerate_goal` | A vertex-form goal with `a2 = 0` (not a parabola). |
| `start_equals_goal` | The goal is already the start. |
| `scene_answer_mismatch` | A `scene` answer without a model scene of the same kind. |
| `table_missing` | The scene has no table. |
| `scene_reveals_answer` | A `function_plot` draws the function a one-variable expression answer asks for (compared like an answer, any variable name). Plot something else, for example the starting curve. |
| `table_shape` | Wrong number of columns, or a row with another length. |
| `table_mismatch` | A table value differs from the computed one by more than 10⁻³. |
| `table_input_invalid` | A table input outside the scene's domain or where the function is undefined. |

Sources:

| Code | Meaning |
|---|---|
| `duplicate_source` / `duplicate_excerpt` | Ids repeat. |
| `unknown_excerpt` | A task cites an excerpt that does not exist. |
| `invalid_location` | Not one of `pages`, `lines`, `section`, or first > last, or 0. |
| `location_outside_excerpt` | A task location outside the excerpt's location. |

Schema 3 (skills, hypotheses, families; see "Schema 3" below):

| Code | Meaning |
|---|---|
| `unknown_skill` | A task, family, hypothesis or skill names a skill the pack does not declare. |
| `unknown_task` | A hypothesis names a probe task the pack does not have. |
| `duplicate_entry` | The same skill, family, hypothesis tag, parameter value, answer part, capability or legacy task twice; a second primary family of one skill; a family with the identifier of a task. |
| `unknown_name` | A name outside the closed list of the core (oracle, measure, derived parameter, structure key, rule, role, objective, interaction, evidence, capability), or a parameter that the family does not have or that has the wrong kind (a list where a whole number is needed, or the reverse). |
| `one_of_fields` | A hypothesis needs exactly one of `rule` and `probe`. |
| `reserve_context` | A task with the role `reserve` has no `context`, or another task has one. |
| `staging_invalid` | A field that stages the model is used where it has no meaning: `show` without a model, `observe` outside a prediction on a model scene or equal to the start state, `model` beside a scene, `optional` on a task that is not of the lesson, per-item steps without a separator. |
| `family_too_large` | The product of the parameter value counts of a family is over 256, or the families of the pack have more than 1024 instances together. |
| `family_id_too_long` | A family identifier is longer than 51 bytes (an instance is `<family>.<12 hex digits>` and must fit 64). |
| `reserve_referenced` | A reserve task is a goal, a prerequisite of another task or a probe of a hypothesis. |
| `instance_undefined` | An instance of a family cannot be built: a derived parameter or the structure key is not defined for these values, two values tie in an order, the sign has no option, or the answer contract is not valid. The path is the family's `params`; the message names the values. |
| `instance_not_distinguishing` | An instance of a primary family gets the same answer by the model of a hypothesis of its skill, so a learner who follows the wrong rule would pass it. |
| `instance_collision` | An instance identifier equals the identifier of a task or of another instance. |
| `template_invalid` | A template has an unclosed or unnamed placeholder, or an item text does not have exactly one `{}`. |

### Check profiles

`Pack::check` and `Pack::parse` apply the rules above to every pack: built-in, imported and stored packs keep 1 to 100 tasks and any mix of answer kinds. The core does not know where a pack came from, so the caller picks a profile: `Pack::check_generated(text)` (or `Pack::check_with(text, &CheckOptions::GENERATED)`, and `Pack::parse_with` for the typed pack) is for a pack a model drafted, the profile of the drafter's `generate::check_reply`. It adds two rules, both for schema 2:

- `generated_task_count`: 3 to 8 tasks (`GENERATED_MIN_TASKS`, `GENERATED_MAX_TASKS`; the prompt already asks for that range). A micro-practice from a conversation has its own profile (`CheckOptions::PRACTICE`, `Pack::check_practice`): 1 to 3 tasks (`PRACTICE_MAX_TASKS`), every other rule of a drafted pack unchanged. With no tasks or more than 100, `no_tasks` and `too_many_tasks` are reported instead.
- `goal_only_guessable`: every goal needs at least one task that is not guessable among the goal task itself and its direct and indirect prerequisites. Guessable (`pack::is_guessable`) means a blind try is right at least one time in four, or the kind is a choice: true or false, a single choice (any number of options), a multi-select among two options, a sequence of two items. A scene state, a number, an integer, an expression, a multi-select among three or more options and a sequence of three or more items are not guessable. The rule is judged only when the goals and the graph are otherwise sound (no cycle, unreachable goal or unreadable task), so one mistake does not raise a second, derived one.

Why `goal_only_guessable` is not applied to every pack: all seven built-in packs pass it, but the rule would make packs that learners imported or stored earlier, and the many small test packs of the core, unreadable for no safety gain; a model draft is new text that can still be repaired. The fixtures of the two rules are in `packs/fixtures/invalid/generated/` (own `expected.json`), so the ordinary fixture suite and the validator CLI, which use the ordinary profile, never see them.

## Schema 3

Schema 3 is schema 2 plus what a task is for, skills, hypotheses and families of generated instances. It is read only when the caller asks (`CheckOptions::AUTHORED`, that is `schema3: true`): `Pack::parse` and `Pack::check` refuse it with `unsupported_schema`, so importing a pack and loading a stored one cannot bring it in, and a drafted pack stays on schema 2. No built-in pack uses it yet. Every rule of schema 2 still applies, except that only tasks with the role `lesson` must lead to a goal.

A pack contains no code. An answer, a derived parameter, a structure key and a wrong rule are each a **name** from the closed list of `pack::oracle`; a template only substitutes values. A new computation is a change of the core.

Top-level fields added: `skills` (required, 1 to 32: `id`, `title`, optional `requires`, no cycles), `hypotheses` (up to 32) and `families` (up to 16).

Task fields added:

| Field | Values | Default |
|---|---|---|
| `skill` | a declared skill | required |
| `objective` | `recall`, `measure` | `recall` |
| `interaction` | `direct`, `predict` | `direct` |
| `evidence` | `graded`, `formative` | `graded` |
| `role` | `lesson`, `practice`, `application`, `reserve` | `lesson` |
| `open` | scene capabilities open before the task is finished: `geometry`, `controls`, `readout`, `table`, `play` | none |
| `context` | label of the situation; required for `reserve`, refused elsewhere | |
| `ladder` | `focus` (text), `examples` (1 to 8 of `{text}`), `solution_steps` (1 to 12 texts) | none |

Staging fields of a task (how a lesson shows it; none of them is an answer):

| Field | Values |
|---|---|
| `intro` | up to 12 steps shown one at a time before the prompt: `{"text": ..., "show": [[values], ...]}`, at most 240 characters each; `show` lists up to 6 states of the model the step marks, and the model moves to the first |
| `observe` | the state a prediction is tested at (`[values]`); required for `interaction: predict` on a model scene |
| `model` | the scene kind explanations are drawn on, for a task or a family without a scene of its own |
| `optional` | `true`: offered on demand beside the course, never in the learner's way and never a prerequisite |

A step of `solution_steps` is a text or `{"text", "show"}`; an example may carry `show`. A family ladder may have `each`: one step per item of a list parameter, `{"of": list, "derive": {name: {"name": "axis_distance"}}, "above": text, "below": text, "on": text}`, rendered before the authored steps with `{x}`, `{item}` and the derived names; the text is chosen by the side of the item's value from the separator of the ordering, and each step marks its item on the model. A staging field that does not fit the task is `staging_invalid`.

`hint` stays the principle level. A reserve task is in no listing (`Pack::summary`, the knowledge map, check items, `next_task`), is never a goal, a prerequisite or a probe, and a family cannot be one.

A hypothesis: `tag`, `skill`, `contrast_prompt` and exactly one of `rule` (a model of the wrong rule) or `probe` (two or more tasks a person checked). Rules: `{"name": "abs"}` (the magnitude), `{"name": "offset", "by": n}` (counted from another zero), `{"name": "measure", "of": "<measure>"}` (another measure). The answer by a rule is computed by the same oracle and compared by the same contract as the correct one.

A family:

| Field | Meaning |
|---|---|
| `id` | at most 51 bytes; an instance is `<id>.<12 hex digits>` |
| `skill`, `title`, `prompt`, `hint` | as for a task; `prompt` and `hint` are templates |
| `primary` | the form levels and the review card are counted on; one per skill |
| `params` | `{name: {"values": [...]}}`: whole numbers or lists of up to 8 whole numbers, within ±1 000 000. The instances are the product, at most 256 per family and 1024 per pack |
| `derive` | `{name: {"name": "quadrant_angle", "args": [ref, quadrant]}}` |
| `variant_key` | a list of parameter names, or `{"name": "quadrant_rank" or "sign_rank", "args": [list]}`: the key of the structure of the solution. Two instances with one key are one variant with other numbers |
| `answer` | see below |
| `objective`, `interaction`, `evidence`, `role`, `open`, `ladder` | as for a task; the focus and the solution steps are templates; an example is fixed text, may name the instance it works through (`params`, every enumerated parameter) and is then never shown for that instance. A session shows one example: for an instance the one picked by its identifier, for a task the first |
| `legacy_ids` | tasks of earlier revisions whose history the family shows; one family per old task |

Answers of a family:

| `kind` | Fields | Contract of the instance |
|---|---|---|
| `sequence` | `oracle` `{"name": "order_by", "of": measure, "args": [list]}`, `item` (text with one `{}`), optional `separator` `{key, text, value}` | put the items, and the separator, in the order of their values |
| `choice` | `oracle` `{"name": "sign_of", "of": measure, "args": [number]}`, `options`, `signs` `{negative, positive, zero?}` | choose the option of the sign |
| `integer` | `param` | type the value of the parameter |
| `composite` | `parts`: 2 to 4 of `{name, label, answer, given?}`; a part is a `choice` or an `integer` | answer every part; `given` marks a part that follows from prerequisites and counts as one in the guess space |

Measures: `identity` (the number), `sine_height` (the sine of that many degrees), `sine_left_negative` (a wrong model: the sign of the cosine times the magnitude of the sine).

Templates: `{name}` is a parameter value (a list is joined by ", "; a negative number is written with U+2212), `{name|sin {}°}` applies the pattern to the value or to each number of a list. The steps of a solution, and nothing else, may also use `{answer}` and, for an ordering with a separator, `{below}` and `{above}`.

When the pack is checked the core builds every instance (`Pack::instances`, `Pack::resolve`): an ordinary task with the family's meta, its own ladder, its structure key and the answers by the wrong rules that differ from the key (`Instance::distinguishes`). An instance without a defined, unique answer is refused (`instance_undefined`); an instance of a primary family that a wrong rule would pass is refused (`instance_not_distinguishing`). The identifier depends only on the family identifier and the enumerated values, so correcting a prompt keeps every identifier.

The parameter a typed answer reads (`integer`) may be named only in solution steps. A rendered prompt, hint or level of help longer than 2000 characters is refused. `legacy_ids` name tasks of earlier revisions only: not a task, a family or an instance of this pack. A formative task (`evidence: formative`) is never graded: `Grade::from_session` gives nothing for it.

Check a schema 3 pack with `validate_pack --authored FILE`; `validate_pack --expand FILE` prints every instance with its answer, one JSON line each, for the author.

Examples: `packs/fixtures/v3/synthetic.json` (tests) and `packs/fixtures/sine-v3-draft.json` (the draft of the sine lesson, written by `automation/gen-sine-v3-draft.py`; not built in).
