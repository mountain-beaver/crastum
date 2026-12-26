//! Checks a reply with tasks and assembles the core tasks into a pack. The host owns the
//! pack's id, revision, goals and prerequisites; the reply only writes the tasks.

use std::collections::HashSet;

use atlas_core::answer::{Answer, ChoiceOption, Expected, normalize_text};
use atlas_core::history::is_slip;
use atlas_core::model::TaskId;
use atlas_core::pack::{CheckOptions, MAX_VARIANTS, Pack};
use serde_json::{Map, Value, json};

use super::checks::{
    asked_before, check_choice, check_task, mix_options, number_slips, prompt_reveals,
};
use super::problems::{
    Problems, point_faults, prose_fault, prose_walk, reply_object, text_fault, unknown_fields,
};
use super::{
    CheckedPractice, MAX_EXPLAIN_CHARS, MAX_TAKEAWAY_CHARS, MAX_TAKEAWAYS, MAX_TASKS,
    PRACTICE_LIMITS, PracticeRequest, PracticeStep, Takeaway,
};
use crate::chat::learner::one_line;
use crate::generate::DraftProblem;

const CORE_FIELDS: [&str; 6] = ["id", "title", "prompt", "hint", "answer", "misconceptions"];
/// Most variants of one task that are looked at: a reply may be full of bad ones.
const MAX_VARIANTS_READ: usize = 2 * MAX_VARIANTS;
/// Asked for only beside another problem: alone it is not worth a second request.
const BESIDE_ONLY: &str = "option_without_reason";
/// Problems a check may be shown with when the repair did not remove them: the key is right,
/// or the bad variant has been dropped.
const FORGIVEN: [&str; 4] = [
    BESIDE_ONLY,
    "right_option_stands_out",
    "choice_asked_before",
    "variant_accepts_mistake",
];
/// Problems that cost the task and leave the others.
const DROPPED: [&str; 2] = ["prompt_reveals_answer", "repeats_earlier_question"];
const EXPLAIN_FIELDS: [&str; 4] = ["kind", "prompt", "key_points", "sample_answer"];

/// A core task of the reply, at its position there.
struct Core {
    at: usize,
    task: Map<String, Value>,
}

/// A step before its task ID is known to be good.
enum Slot {
    Core(usize),
    Explain(PracticeStep),
}

pub(super) fn check(
    reply: &str,
    truncated: bool,
    req: &PracticeRequest,
) -> Result<CheckedPractice, Vec<DraftProblem>> {
    let mut out = Problems::default();
    let checked = match reply_object(reply, PRACTICE_LIMITS.max_output_bytes) {
        Ok(mut root) => {
            // Marks leave every field but the explanations before anything is checked.
            atlas_core::marks::clean_fields(&mut root);
            check_object(&root, req, &mut out)
        }
        Err(code) => {
            out.push(code, "");
            None
        }
    };
    if out.list().iter().all(|p| p.code == BESIDE_ONLY) {
        out = Problems::default();
    }
    match checked {
        Some(practice) if out.is_empty() => Ok(practice),
        _ => {
            if out.is_empty() {
                out.push("invalid", "");
            }
            Err(out.into_vec(truncated))
        }
    }
}

/// See [`super::settle_practice`].
pub(super) fn settle(reply: &str, req: &PracticeRequest) -> Option<CheckedPractice> {
    let mut root = reply_object(reply, PRACTICE_LIMITS.max_output_bytes).ok()?;
    atlas_core::marks::clean_fields(&mut root);
    // Each round but the last leaves out at least one task.
    for _ in 0..=MAX_TASKS {
        let mut out = Problems::default();
        let checked = check_object(&root, req, &mut out);
        let bad: Vec<usize> = (0..usize::from(MAX_TASKS))
            .filter(|i| {
                let path = format!("/tasks/{i}/prompt");
                (out.list().iter()).any(|p| DROPPED.contains(&p.code) && p.path == path)
            })
            .collect();
        if bad.is_empty() {
            let fine = out.list().iter().all(|p| FORGIVEN.contains(&p.code));
            return checked.filter(|_| fine);
        }
        leave_out(&mut root, &bad);
    }
    None
}

/// Takes tasks out of a reply; the points keep only the tasks that stay.
fn leave_out(root: &mut Map<String, Value>, bad: &[usize]) {
    if let Some(tasks) = root.get_mut("tasks").and_then(Value::as_array_mut) {
        let mut at = 0;
        tasks.retain(|_| {
            at += 1;
            !bad.contains(&(at - 1))
        });
    }
    let points = root.get_mut("takeaways").and_then(Value::as_array_mut);
    for list in points
        .into_iter()
        .flatten()
        .filter_map(|p| p.get_mut("tasks")?.as_array_mut())
    {
        let places = std::mem::take(list);
        *list = (places.iter().filter_map(place))
            .filter(|at| !bad.contains(at))
            .map(|at| json!(at - bad.iter().filter(|b| **b < at).count() + 1))
            .collect();
    }
}

/// The place (from 0) of a task the reply names by its number (from 1).
fn place(number: &Value) -> Option<usize> {
    usize::try_from(number.as_u64()?).ok()?.checked_sub(1)
}

/// Whether a point may be shown and sent: one plain sentence in its limits.
pub(super) fn point_ok(text: &str) -> bool {
    text_fault(text, MAX_TAKEAWAY_CHARS).is_none() && prose_fault(text).is_none()
}

/// The good points to remember of a reply. A bad one is dropped and never a problem: the
/// tasks are what the learner asked for.
fn takeaways(root: &mut Map<String, Value>) -> Vec<Takeaway> {
    let list = root.remove("takeaways");
    let steps = root
        .get("tasks")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut out: Vec<Takeaway> = Vec::new();
    let list = list.as_ref().and_then(Value::as_array);
    for item in list.into_iter().flatten().take(2 * MAX_TAKEAWAYS) {
        let Some(text) = item.get("text").and_then(Value::as_str) else {
            continue;
        };
        if text.chars().nth(2 * MAX_TAKEAWAY_CHARS).is_some() {
            continue;
        }
        // One line without hidden characters; a cut point would be a wrong one.
        let text = one_line(text, 2 * MAX_TAKEAWAY_CHARS);
        let text = text.as_str();
        let known = |t: &Takeaway| normalize_text(&t.text, false) == normalize_text(text, false);
        if !point_ok(text) || out.iter().any(known) || out.len() == MAX_TAKEAWAYS {
            continue;
        }
        let numbers = item.get("tasks").and_then(Value::as_array);
        let mut tasks: Vec<usize> = (numbers.into_iter().flatten().take(usize::from(MAX_TASKS)))
            .filter_map(place)
            .filter(|at| *at < steps)
            .collect();
        tasks.sort_unstable();
        tasks.dedup();
        out.push(Takeaway {
            text: text.to_string(),
            tasks,
        });
    }
    out
}

fn check_object(
    root: &Map<String, Value>,
    req: &PracticeRequest,
    out: &mut Problems,
) -> Option<CheckedPractice> {
    let (mut root, variants) = split_variants(root);
    let takeaways = takeaways(&mut root);
    let root = &root;
    unknown_fields(root, &["title", "locale", "tasks"], "", out);
    check_header(root, out);
    let (slots, mut cores) = read_tasks(root, req, out);
    for core in &mut cores {
        let path = format!("/tasks/{}", core.at);
        let good = variants
            .get(core.at)
            .map(|list| good_variants(&core.task, list, &path, req, out))
            .unwrap_or_default();
        if !good.is_empty() {
            core.task.insert("variants".into(), Value::Array(good));
        }
    }
    for (key, value) in root {
        prose_walk(value, &super::problems::key_path("", key), out);
    }
    let pack = if cores.is_empty() {
        None
    } else {
        let built = build_pack(root, &cores, req, out);
        // Core steps must never come out without their pack.
        if built.is_none() && out.is_empty() {
            out.push("invalid", "");
        }
        built
    };
    let title = root.get("title").and_then(Value::as_str)?.to_string();
    let steps = slots
        .into_iter()
        .map(|slot| match slot {
            Slot::Explain(step) => Some(step),
            Slot::Core(k) => {
                let id = cores.get(k)?.task.get("id")?.as_str()?;
                Some(PracticeStep::Core {
                    task_id: id.to_string(),
                })
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(CheckedPractice {
        title,
        steps,
        pack,
        takeaways,
    })
}

/// The reply without the variants of its core tasks, and those variants by the task's
/// place: a bad one is dropped and must not be a problem of the reply.
fn split_variants(root: &Map<String, Value>) -> (Map<String, Value>, Vec<Vec<Value>>) {
    let mut root = root.clone();
    let tasks = root.get_mut("tasks").and_then(Value::as_array_mut);
    let variants = tasks
        .into_iter()
        .flatten()
        .take(usize::from(MAX_TASKS))
        .map(|task| {
            let core = task.get("kind").and_then(Value::as_str) == Some("core");
            let taken = task
                .as_object_mut()
                .filter(|_| core)
                .and_then(|t| t.remove("variants"));
            match taken {
                Some(Value::Array(list)) => list,
                _ => Vec::new(),
            }
        })
        .collect();
    (root, variants)
}

/// The first [`MAX_VARIANTS`] variants that hold every rule of a task. Each is asked for
/// alone beside the ones already taken, so a repeated prompt is dropped and not both. One
/// that takes a mistake of the task is a problem of the reply, not only dropped: it asks
/// the other side, and the model is asked once to write it anew.
fn good_variants(
    task: &Map<String, Value>,
    list: &[Value],
    path: &str,
    req: &PracticeRequest,
    out: &mut Problems,
) -> Vec<Value> {
    let mut good: Vec<Value> = Vec::new();
    for (i, item) in list.iter().enumerate().take(MAX_VARIANTS_READ) {
        if good.len() == MAX_VARIANTS {
            break;
        }
        let Some(mut variant) = item.as_object().cloned() else {
            continue;
        };
        let mut faults = Problems::default();
        number_slips(&mut variant);
        check_task(&mut variant, "", &mut faults);
        check_prompt(&variant, "", req, &mut faults);
        let variant = Value::Object(variant);
        prose_walk(&variant, "", &mut faults);
        if !faults.is_empty() {
            continue;
        }
        good.push(variant);
        if !variants_hold(task, &good) {
            good.pop();
        } else if good.last().is_some_and(|v| accepts_mistake(task, v)) {
            good.pop();
            out.push("variant_accepts_mistake", &format!("{path}/variants/{i}"));
        } else if let Some(kept) = good.last().and_then(Value::as_object) {
            check_choice(kept, &format!("{path}/variants/{i}"), out);
        }
    }
    good
}

/// Whether `variant` does not plainly refuse a wrong answer that `task` lists: whoever
/// repeats the mistake must get the variant wrong too. A typed answer is graded by the
/// variant itself, so right and "try again" (`alt`, case) both count; an option is compared
/// by its words, as its key means nothing in another list. A slip is no mistake of a rule: the
/// option it explains may be right in another case. Numbers are not compared: the
/// same number can be right for another calculation. A task or variant the core cannot
/// read is reported by its own rules.
fn accepts_mistake(task: &Map<String, Value>, variant: &Value) -> bool {
    let mut base = task.clone();
    base.insert("id".into(), json!("probe"));
    base.insert("variants".into(), json!([variant]));
    // A guessable task may stand only before one that is not.
    let goal = json!({"id": "goal", "title": "probe", "prompt": "probe", "hint": "probe",
        "answer": {"kind": "integer", "value": 1}, "requires": ["probe"]});
    let pack = json!({
        "schema": 2, "id": "probe", "rev": 1, "locale": "en", "title": "probe",
        "goals": ["goal"], "tasks": [base, goal],
    });
    let Ok(pack) = Pack::parse_with(&pack.to_string(), &CheckOptions::PRACTICE) else {
        return false;
    };
    let Ok(id) = TaskId::new("probe") else {
        return false;
    };
    let (Some(base), Some(other)) = (pack.version(&id, 0), pack.version(&id, 1)) else {
        return false;
    };
    base.misconceptions
        .iter()
        .filter(|m| !is_slip(&m.tag))
        .flat_map(|m| &m.answers)
        .any(|wrong| match (wrong, &base.answer, &other.answer) {
            (Answer::Text { .. }, _, to) => !matches!(to.check(wrong), Ok(v) if !v.correct),
            (
                Answer::Key { key },
                Expected::KeyedChoice { options, .. },
                Expected::KeyedChoice {
                    options: others,
                    correct,
                },
            ) => same_words(options, key, others, correct),
            _ => false,
        })
}

/// Whether the option `key` of `options` reads as the option `correct` of `others`. Case
/// does not count, unless one of the lists tells two options apart by it ("Sie", "sie").
fn same_words(options: &[ChoiceOption], key: &str, others: &[ChoiceOption], correct: &str) -> bool {
    let text = |list: &[ChoiceOption], key: &str| {
        list.iter().find(|o| o.key == key).map(|o| o.text.clone())
    };
    let (Some(wrong), Some(right)) = (text(options, key), text(others, correct)) else {
        return false;
    };
    let case_tells = [options, others].iter().any(|list| {
        let folded: HashSet<String> = list
            .iter()
            .map(|o| normalize_text(&o.text, false))
            .collect();
        folded.len() < list.len()
    });
    normalize_text(&wrong, case_tells) == normalize_text(&right, case_tells)
}

/// Asks the core about the variants of a task, in a pack of that task alone. What it says
/// of the task itself is reported with the reply's own pack.
fn variants_hold(task: &Map<String, Value>, variants: &[Value]) -> bool {
    let mut task = task.clone();
    task.insert("id".into(), json!("probe"));
    task.insert("variants".into(), json!(variants));
    let pack = json!({
        "schema": 2, "id": "probe", "rev": 1, "locale": "en", "title": "probe",
        "goals": ["probe"], "tasks": [task],
    });
    !Pack::check_practice(&pack.to_string())
        .problems
        .iter()
        .any(|p| p.path.starts_with("/tasks/0/variants"))
}

/// A pack of one task, for asking the core about a title, a locale or an answer.
fn probe(header: [Option<&Value>; 2], answer: Value) -> String {
    let mut pack = json!({
        "schema": 2,
        "id": "probe",
        "rev": 1,
        "goals": ["probe"],
        "tasks": [{"id": "probe", "title": "probe", "prompt": "probe", "hint": "probe", "answer": answer}],
    });
    for (field, value) in ["title", "locale"].into_iter().zip(header) {
        if let Some(v) = value {
            pack[field] = v.clone();
        }
    }
    pack.to_string()
}

/// Title and locale by the core's rules, also when no task goes into a pack.
fn check_header(root: &Map<String, Value>, out: &mut Problems) {
    let answer = json!({"kind": "integer", "value": 1});
    let text = probe([root.get("title"), root.get("locale")], answer);
    for p in Pack::check_practice(&text).problems {
        out.push(p.code, &p.path);
    }
}

/// `atlas_core::pack::is_guessable`, asked through the core's own goal rule. An answer
/// the core cannot read counts as not guessable; the pack check refuses it anyway.
fn guessable(answer: Option<&Value>) -> bool {
    let Some(answer) = answer else {
        return false;
    };
    let header = [Some(&Value::from("probe")), Some(&Value::from("en"))];
    Pack::check_practice(&probe(header, answer.clone()))
        .problems
        .iter()
        .any(|p| p.code == "goal_only_guessable")
}

fn read_tasks(
    root: &Map<String, Value>,
    req: &PracticeRequest,
    out: &mut Problems,
) -> (Vec<Slot>, Vec<Core>) {
    let (mut slots, mut cores) = (Vec::new(), Vec::new());
    let list = match root.get("tasks") {
        Some(Value::Array(list)) => list,
        Some(_) => {
            out.push("wrong_type", "/tasks");
            return (slots, cores);
        }
        None => {
            out.push("missing_field", "/tasks");
            return (slots, cores);
        }
    };
    if list.is_empty() || list.len() > usize::from(req.count) {
        out.push("practice_task_count", "/tasks");
    }
    let is_core = |t: &Value| t.get("kind").and_then(Value::as_str) == Some("core");
    if req.ask.is_some() && !list.is_empty() && !list.iter().any(is_core) {
        out.push("practice_core_missing", "/tasks");
    }
    for (i, item) in list.iter().take(usize::from(MAX_TASKS)).enumerate() {
        let path = format!("/tasks/{i}");
        let Some(map) = item.as_object() else {
            out.push("wrong_type", &path);
            continue;
        };
        match map.get("kind").map(Value::as_str) {
            Some(Some("core")) => {
                let mut task = map.clone();
                task.remove("kind");
                // Fields the core would accept but a practice may not set.
                task.retain(|k, _| CORE_FIELDS.contains(&k.as_str()));
                let allowed = [&["kind"][..], &CORE_FIELDS[..]].concat();
                unknown_fields(map, &allowed, &path, out);
                number_slips(&mut task);
                check_task(&mut task, &path, out);
                check_choice(&task, &path, out);
                check_prompt(&task, &path, req, out);
                slots.push(Slot::Core(cores.len()));
                cores.push(Core { at: i, task });
            }
            Some(Some("explain")) => {
                check_prompt(map, &path, req, out);
                if let Some(step) = read_explain(map, &path, out) {
                    slots.push(Slot::Explain(step));
                }
            }
            Some(Some(_)) => out.push("unknown_task_kind", &format!("{path}/kind")),
            Some(None) => out.push("wrong_type", &format!("{path}/kind")),
            None => out.push("missing_field", &format!("{path}/kind")),
        }
    }
    (slots, cores)
}

/// The question of a task or a variant: it neither holds its answer nor was asked before.
fn check_prompt(task: &Map<String, Value>, path: &str, req: &PracticeRequest, out: &mut Problems) {
    let Some(prompt) = task.get("prompt").and_then(Value::as_str) else {
        return;
    };
    // Longer ones are refused by the pack check.
    if prompt.chars().nth(MAX_EXPLAIN_CHARS).is_some() {
        return;
    }
    let path = format!("{path}/prompt");
    if prompt_reveals(prompt, task.get("answer")) {
        out.push("prompt_reveals_answer", &path);
    }
    if asked_before(prompt, &req.earlier) {
        // "Which statement is true?" may have other options now: they are not stored apart, so
        // such a task is asked for anew once and never thrown away.
        let kind = task
            .get("answer")
            .and_then(|a| a.get("kind"))
            .and_then(Value::as_str);
        let picked = matches!(
            kind,
            Some("choice" | "multi_select" | "sequence" | "boolean")
        );
        let code = if picked {
            "choice_asked_before"
        } else {
            "repeats_earlier_question"
        };
        out.push(code, &path);
    }
}

fn explain_text(
    map: &Map<String, Value>,
    field: &str,
    path: &str,
    out: &mut Problems,
) -> Option<String> {
    let path = format!("{path}/{field}");
    let code = match map.get(field) {
        None => "missing_field",
        Some(Value::String(s)) => match text_fault(s, MAX_EXPLAIN_CHARS) {
            None => return Some(s.clone()),
            Some(code) => code,
        },
        Some(_) => "wrong_type",
    };
    out.push(code, &path);
    None
}

fn explain_points(map: &Map<String, Value>, path: &str, out: &mut Problems) -> Option<Vec<String>> {
    let path = format!("{path}/key_points");
    let list = match map.get("key_points") {
        Some(Value::Array(list)) => list,
        Some(_) => {
            out.push("wrong_type", &path);
            return None;
        }
        None => {
            out.push("missing_field", &path);
            return None;
        }
    };
    if let Some(i) = list.iter().position(|v| !v.is_string()) {
        out.push("wrong_type", &format!("{path}/{i}"));
        return None;
    }
    let points: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
    let faults = point_faults(&points);
    for (i, code) in &faults {
        match i {
            Some(i) => out.push(code, &format!("{path}/{i}")),
            None => out.push(code, &path),
        }
    }
    faults
        .is_empty()
        .then(|| points.into_iter().map(str::to_string).collect())
}

fn read_explain(map: &Map<String, Value>, path: &str, out: &mut Problems) -> Option<PracticeStep> {
    unknown_fields(map, &EXPLAIN_FIELDS, path, out);
    let prompt = explain_text(map, "prompt", path, out);
    let key_points = explain_points(map, path, out);
    let sample_answer = explain_text(map, "sample_answer", path, out);
    Some(PracticeStep::Explain {
        prompt: prompt?,
        key_points: key_points?,
        sample_answer: sample_answer?,
    })
}

/// The goals and prerequisites of the core tasks: every task that cannot be guessed is a
/// goal, and a guessable one is a prerequisite of the next such task, else of the last
/// one before it. With none, all are goals and the core refuses them.
struct Graph {
    goals: Vec<(usize, String)>,
    requires: Vec<Vec<String>>,
}

fn graph(cores: &[Core]) -> Graph {
    let guess: Vec<bool> = cores
        .iter()
        .map(|c| guessable(c.task.get("answer")))
        .collect();
    // Only a valid ID, once: a bad or repeated one is reported at its task, and naming
    // it again in the graph would only add derived problems.
    let mut seen: Vec<&str> = Vec::new();
    let ids: Vec<Option<&str>> = cores
        .iter()
        .map(|c| {
            let id = c.task.get("id").and_then(Value::as_str)?;
            let fresh = atlas_core::model::check_id(id).is_ok() && !seen.contains(&id);
            seen.push(id);
            fresh.then_some(id)
        })
        .collect();
    let solid: Vec<usize> = (0..cores.len())
        .filter(|&i| !guess[i] && ids[i].is_some())
        .collect();
    let all_guessable = guess.iter().all(|&g| g);
    let goals = (0..cores.len())
        .filter(|&i| all_guessable || !guess[i])
        .filter_map(|i| Some((i, ids[i]?.to_string())))
        .collect();
    let mut requires = vec![Vec::new(); cores.len()];
    for (i, id) in ids.iter().enumerate() {
        let (true, Some(id)) = (guess[i], id) else {
            continue;
        };
        let next = solid.iter().find(|&&s| s > i);
        if let Some(&target) = next.or_else(|| solid.iter().rfind(|&&s| s < i)) {
            requires[target].push(id.to_string());
        }
    }
    Graph { goals, requires }
}

/// Codes that only follow from another mistake in the graph the host built.
const DERIVED: [&str; 5] = [
    "no_goals",
    "orphan_task",
    "duplicate_goal",
    "unknown_goal",
    "goal_unreachable",
];

/// A path into the assembled pack as a path into the reply.
fn reply_path(path: &str, cores: &[Core], goals: &[(usize, String)]) -> String {
    let split = |rest: &str| -> Option<(usize, String)> {
        let (index, tail) = match rest.find('/') {
            Some(at) => (&rest[..at], &rest[at..]),
            None => (rest, ""),
        };
        Some((index.parse().ok()?, tail.to_string()))
    };
    if let Some((j, tail)) = path.strip_prefix("/tasks/").and_then(split)
        && let Some(core) = cores.get(j)
    {
        return format!("/tasks/{}{tail}", core.at);
    }
    if let Some((k, _)) = path.strip_prefix("/goals/").and_then(split)
        && let Some(core) = goals.get(k).and_then(|(i, _)| cores.get(*i))
    {
        return format!("/tasks/{}", core.at);
    }
    if path == "/goals" {
        return "/tasks".to_string();
    }
    path.to_string()
}

fn build_pack(
    root: &Map<String, Value>,
    cores: &[Core],
    req: &PracticeRequest,
    out: &mut Problems,
) -> Option<Pack> {
    let Graph { goals, requires } = graph(cores);
    let tasks: Vec<Value> = cores
        .iter()
        .zip(requires)
        .map(|(core, requires)| {
            let mut task = core.task.clone();
            if !requires.is_empty() {
                task.insert("requires".into(), json!(requires));
            }
            Value::Object(task)
        })
        .collect();
    let goal_ids: Vec<&str> = goals.iter().map(|(_, id)| id.as_str()).collect();
    let mut pack = json!({
        "schema": 2,
        "id": req.pack_id,
        "rev": 1,
        "goals": goal_ids,
        "tasks": tasks,
    });
    for field in ["title", "locale"] {
        if let Some(v) = root.get(field) {
            pack[field] = v.clone();
        }
    }
    // Problems name a place in the reply, so the options are mixed only after the check.
    let text = pack.to_string();
    let report = Pack::check_with(&text, &CheckOptions::PRACTICE);
    if report.valid {
        for task in pack["tasks"].as_array_mut().into_iter().flatten() {
            if let Some(task) = task.as_object_mut() {
                mix_options(task, req.pack_id.as_str());
            }
        }
        let text = pack.to_string();
        return match Pack::parse_with(&text, &CheckOptions::PRACTICE) {
            Ok(pack) => Some(pack),
            Err(_) => {
                out.push("invalid", "");
                None
            }
        };
    }
    // The header was reported by its own probe.
    let problems = report
        .problems
        .iter()
        .filter(|p| p.path != "/title" && p.path != "/locale");
    let only_derived = out.is_empty() && problems.clone().all(|p| DERIVED.contains(&p.code));
    for p in problems.filter(|p| only_derived || !DERIVED.contains(&p.code)) {
        out.push(p.code, &reply_path(&p.path, cores, &goals));
    }
    None
}
