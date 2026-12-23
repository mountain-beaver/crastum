//! Checks a reply with tasks and assembles the core tasks into a pack. The host owns the
//! pack's id, revision, goals and prerequisites; the reply only writes the tasks.

use atlas_core::pack::{CheckOptions, Pack};
use serde_json::{Map, Value, json};

use super::problems::{
    Problems, point_faults, prose_walk, reply_object, text_fault, unknown_fields,
};
use super::{
    CheckedPractice, MAX_EXPLAIN_CHARS, MAX_TASKS, PRACTICE_LIMITS, PracticeRequest, PracticeStep,
};
use crate::generate::DraftProblem;

const CORE_FIELDS: [&str; 6] = ["id", "title", "prompt", "hint", "answer", "misconceptions"];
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
        Ok(root) => check_object(&root, req, &mut out),
        Err(code) => {
            out.push(code, "");
            None
        }
    };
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

fn check_object(
    root: &Map<String, Value>,
    req: &PracticeRequest,
    out: &mut Problems,
) -> Option<CheckedPractice> {
    unknown_fields(root, &["title", "locale", "tasks"], "", out);
    check_header(root, out);
    let (slots, cores) = read_tasks(root, req, out);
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
    Some(CheckedPractice { title, steps, pack })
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
                slots.push(Slot::Core(cores.len()));
                cores.push(Core { at: i, task });
            }
            Some(Some("explain")) => {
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
    let text = pack.to_string();
    let report = Pack::check_with(&text, &CheckOptions::PRACTICE);
    if report.valid {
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
