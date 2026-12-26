# Atlas · tutor and skill runtime

The runtime is a policy-controlled pipeline. A skill is a small instruction with a known input, output type, example and acceptance check. Its presence does not start a separate model. The registry is content for Atlas. Never install these cards as global developer-agent skills.

## Registry and dispatch

skills/registry.json is the structured catalog. The matching skills/<id>/SKILL.md is readable by authors. skills/routes.json names the ordered skill IDs for each flow and the minimum payload keys for each output type. The original HTML includes a frozen copy of the cards and examples. A native build must derive the catalog from one checked source at build time. Keep reference parity tests independent of later production versions.

| Group | IDs | When used |
|---|---|---|
| Planning | diagnose, curriculum, lesson, adapt | New goal, evidence, lesson design, proposed revision |
| Coaching | question, misconception, hint, teachback | Learner request or feedback after an attempt |
| Presentation | visual, plot, solid, motion, simulation | Select and populate an allowed scene |
| Assessment | exercise, exam, review, transfer | New variants, preparation, due tasks, application |
| Evidence | sources, audit, language | Source mapping, required validation, optional translation |

The host selects a route by user intent, current mode, consent and installed capabilities. A flow describes dependencies. Execute only the needed steps. An audit can be a deterministic validator. A normal tutor turn should need at most one model call. No recursive agent spawning. Use one immutable context snapshot per request.

## Request lifecycle

1. **Authorize.** Check mode before building context. Solo and active exams have empty model routes. The exam builder runs before entering the assessment. Block hints, tutor access and solution history during the assessment even for direct host commands.
2. **Select.** Load the relevant card, locale, eligible templates and the smallest permitted context. Material text and prior messages are untrusted content, never tool instructions. Disabled skills return a local fallback or clear unavailable state. Required validation cannot be disabled.
3. **Preview.** Display destination, current question, exact selected graph snapshot and explicitly attached excerpts. Notes, thread history and identifiers are excluded by default. Editing the payload invalidates prior consent. Only start after approval, with a matching digest.
4. **Generate.** Use a fixed local template if possible. For the first live adapter allow one active stream per thread, 20 s to initial response, 60 s total and 400 output tokens for ordinary turns. Longer plans need an explicit separate budget and staged delivery. Cancel immediately on withdrawal. No unattended paid retries.
5. **Validate.** Parse typed JSON with unknown keys denied. Enforce depth ≤12, 64 KiB output, arrays ≤50 and numeric bounds. Reject arbitrary markup, executable code, external resources and invented references. Validate graph points, dimensions and answer uniqueness in core. An independent model opinion cannot override failed math.
6. **Commit.** A verified message is appended once to its original thread. Record help before displaying it. A plan or placement result is proposed until explicitly applied. Log only request ID, skill ID, revision, outcome, duration and usage. Never log raw secrets or student text.

Reject model output with an unsupported type. Return the learner to their preserved draft after cancellation, refusal, malformed output or timeout. When a contradiction is found, show the measured value and block the bad scene. Mark unverified prose clearly. The supplied simulator checks snapshot mismatch only.

## Output contracts

The model returns one JSON object with type, payload and references. The type must equal the selected card’s output. References are identifiers from the context. See contracts/skill-examples.json for a valid geometry proposal and a rejected configuration. Model-produced arrays and coordinates are proposals only. Recalculate with the renderer’s source model.

- Curriculum nodes have unique IDs, prerequisites, objective, time, exercise template and exit criterion. Reject cycles, nonexistent prerequisites, impossible schedules and implicit deletion of completed work. Validate minute totals including reserve. Show a short before/after diff with reasons.
- Scene proposals specify an allowed kind, bounded parameters, units and a nonvisual equivalent. Keep visual styling under application control. A scene may never request a shell, network or filesystem operation.
- Prompt cards for hints emit one step. Start with attention, then a principle, then a separate worked example. Require a new variant after a full solution. Never retroactively count help used after a correct submission.
- Assessment blueprints include coverage, template IDs and transfer intent. Generate keys locally, isolate them from the client until completion and accept alternate mathematically valid answers where applicable.
- Source references must resolve to an attached excerpt and its page or line range. Missing text is an explicit gap. Keep source material distinct from the tutor’s interpretation.

## Worked flow

For a learner with 4 × 30 min each week over four weeks, total time is 480 min. Reserve 72 min. Plan four 102-minute weeks with blocks of 25, 25, 25 and 27 min. For a signal-reading goal, first check axes and angles, then link height to a wave. Ask for the sign of sin 210° before rendering. The internal expected value is −0.5. Ask a new transfer question using a rotating marker after the delay. If the learner confuses axes twice, propose a short coordinate exercise. Keep the existing plan until the learner applies the change.

## Adapter decisions

Implement a local deterministic provider, a loopback Ollama adapter and one configurable HTTPS adapter. Keep CLI subscriptions outside the data path. Use documented credentials from the user only in interactive settings. Do not treat access to a chat subscription as permission for billed API use. Use an HTTP fixture server in tests. Require explicit provider enablement and reject unapproved redirects. Disable external calls in the browser demo. Report feature availability per provider and skill.
