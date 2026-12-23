//! Schema 3: the fields it adds to schema 2 (what a task is for, skills, hypotheses,
//! families), their validation and their canonical JSON. The walker is the one of
//! schema 2 ([`super::v2`]); every name of a computation is looked up in the closed
//! list of [`super::oracle`], and nothing in a pack is evaluated.

use super::family::{
    AnswerSpec, Capability, DeriveSpec, Each, Example, Family, Grading, Hypothesis, InstanceError,
    Interaction, Ladder, Meta, Objective, ParamValue, PartSpec, Role, Separator, Skill, Step,
    VariantKey, template_names,
};
use super::oracle::{Derive, ItemFn, Measure, Normalize, Rule};
use super::v2::{Checker, Loc, TaskParts, obj};
use super::{IssueKind, MAX_TEXT_CHARS, MAX_TITLE_CHARS, Pack, Task, graph, truncate};
use crate::answer::ChoiceOption;
use crate::limits::{
    MAX_ANSWER_PARTS, MAX_FAMILIES, MAX_FAMILY_ID_LEN, MAX_FAMILY_INSTANCES, MAX_FAMILY_PARAMS,
    MAX_HYPOTHESES, MAX_LADDER_EXAMPLES, MAX_PACK_INSTANCES, MAX_PARAM_LIST, MAX_PARAM_MAGNITUDE,
    MAX_SKILLS,
};
use crate::model::TaskId;
use crate::pedagogy::ladder::MAX_SOLUTION_STEPS;
use crate::scene::{SceneKind, SceneState};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Fields a task of schema 3 must have besides those of schema 2.
pub(super) const TASK_REQUIRED: [&str; 1] = ["skill"];
/// Fields a task of schema 3 may have besides those of schema 2.
pub(super) const TASK_OPTIONAL: [&str; 11] = [
    "objective",
    "interaction",
    "evidence",
    "role",
    "open",
    "context",
    "ladder",
    "model",
    "intro",
    "observe",
    "optional",
];
/// Most steps before a prompt.
const MAX_INTRO_STEPS: usize = 12;
/// Most states one step or example marks on the model.
const MAX_SHOWN_STATES: usize = 6;
/// Longest text of one step before a prompt, in characters: a step is one thought.
const MAX_INTRO_TEXT_CHARS: usize = 240;
/// Top-level fields schema 3 adds: `skills` is required.
pub(super) const PACK_REQUIRED: [&str; 1] = ["skills"];
/// Optional top-level fields schema 3 adds.
pub(super) const PACK_OPTIONAL: [&str; 2] = ["hypotheses", "families"];

/// Names a solution step may use besides the parameters: the answer and, for an
/// ordering with a separator, its two sides. No other text of a family may use them.
pub(super) const ANSWER_NAMES: [&str; 3] = ["answer", "below", "above"];

/// What schema 3 adds to a pack.
#[derive(Default)]
pub(super) struct Extras {
    pub skills: Vec<Skill>,
    pub hypotheses: Vec<Hypothesis>,
    pub families: Vec<Family>,
}

/// The shape of a family parameter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Int,
    List,
}

impl Checker {
    /// A name from a closed list.
    fn named<T>(&mut self, v: &Value, at: &Loc, find: impl Fn(&str) -> Option<T>) -> Option<T> {
        let s = self.string(v, at)?;
        let found = find(s);
        if found.is_none() {
            self.push(at, IssueKind::UnknownName { name: truncate(s) });
        }
        found
    }

    fn param_int(&mut self, v: &Value, at: &Loc) -> Option<i64> {
        self.integer(v, at, -MAX_PARAM_MAGNITUDE, MAX_PARAM_MAGNITUDE)
    }

    fn param_value(&mut self, v: &Value, at: &Loc) -> Option<ParamValue> {
        if v.is_array() {
            let list = self.array(v, at, 1, MAX_PARAM_LIST)?;
            let before = self.count();
            let mut out = Vec::new();
            for (i, x) in list.iter().enumerate() {
                if let Some(x) = self.param_int(x, &at.idx(i)) {
                    if out.contains(&x) {
                        self.push(&at.idx(i), IssueKind::DuplicateEntry { id: x.to_string() });
                    }
                    out.push(x);
                }
            }
            (self.count() == before).then_some(ParamValue::List(out))
        } else {
            self.param_int(v, at).map(ParamValue::Int)
        }
    }

    /// A template: bounded text whose placeholders all name something in `names`.
    fn template(&mut self, v: &Value, at: &Loc, names: &[&str]) -> Option<String> {
        let text = self.text(v, at, MAX_TEXT_CHARS)?;
        match template_names(&text) {
            Err(detail) => {
                self.push(
                    at,
                    IssueKind::TemplateInvalid {
                        detail: detail.to_owned(),
                    },
                );
                None
            }
            Ok(used) => {
                let before = self.count();
                for name in used {
                    if !names.contains(&name) {
                        self.push(
                            at,
                            IssueKind::UnknownName {
                                name: truncate(name),
                            },
                        );
                    }
                }
                (self.count() == before).then_some(text)
            }
        }
    }

    /// The ladder of a task (`names` is `None`: plain texts) or of a family (templates
    /// over `names`; steps may also use [`ANSWER_NAMES`]).
    fn ladder(
        &mut self,
        v: &Value,
        at: &Loc,
        names: Option<(&[&str], &BTreeMap<String, Shape>, bool)>,
        kind: Option<SceneKind>,
    ) -> Option<Ladder> {
        let before = self.count();
        let m = self.object(v, at)?;
        let optional: &[&'static str] = if names.is_some() {
            &["focus", "examples", "solution_steps", "each"]
        } else {
            &["focus", "examples", "solution_steps"]
        };
        self.fields(m, at, &[], optional);
        let plain: [&str; 0] = [];
        let (text_names, shapes) = match names {
            Some((n, s, _)) => (n, Some(s)),
            None => (&plain[..], None),
        };
        // A step may show the answer; its two sides exist only for an ordering with a
        // separator.
        let mut step_names: Vec<&str> = text_names.to_vec();
        match names {
            Some((_, _, true)) => step_names.extend(ANSWER_NAMES),
            Some(_) => step_names.push(ANSWER_NAMES[0]),
            None => {}
        }
        let text = |c: &mut Checker, v: &Value, at: &Loc, names: &[&str]| match shapes {
            Some(_) => c.template(v, at, names),
            None => c.text(v, at, MAX_TEXT_CHARS),
        };
        let focus = m
            .get("focus")
            .and_then(|v| text(self, v, &at.child("focus"), text_names));
        let mut examples = Vec::new();
        if let Some(list) = m
            .get("examples")
            .and_then(|v| self.array(v, &at.child("examples"), 1, MAX_LADDER_EXAMPLES))
        {
            for (i, e) in list.iter().enumerate() {
                let eat = at.child("examples").idx(i);
                let Some(em) = self.object(e, &eat) else {
                    continue;
                };
                // An example is plain text about its own data; in a family it may say
                // which instance it works through, and is never shown for that one.
                let optional: &[&'static str] = if shapes.is_some() {
                    &["params", "show"]
                } else {
                    &["show"]
                };
                self.fields(em, &eat, &["text"], optional);
                let show = match em.get("show") {
                    Some(v) => self.shown(v, &eat.child("show"), kind),
                    None => Vec::new(),
                };
                let text = em
                    .get("text")
                    .and_then(|v| self.text(v, &eat.child("text"), MAX_TEXT_CHARS));
                let mut params = BTreeMap::new();
                if let (Some(shapes), Some(pm)) = (
                    shapes,
                    em.get("params")
                        .and_then(|v| self.object(v, &eat.child("params"))),
                ) {
                    if !pm.is_empty() && pm.len() != shapes.len() {
                        self.push(
                            &eat.child("params"),
                            IssueKind::TooFewItems {
                                min: shapes.len(),
                                count: pm.len(),
                            },
                        );
                    }
                    for (k, pv) in pm {
                        let pat = eat.child("params").key(k);
                        let Some(value) = self.param_value(pv, &pat) else {
                            continue;
                        };
                        let shape = match value {
                            ParamValue::Int(_) => Shape::Int,
                            ParamValue::List(_) => Shape::List,
                        };
                        if shapes.get(k) != Some(&shape) {
                            self.push(&pat, IssueKind::UnknownName { name: truncate(k) });
                        }
                        params.insert(k.clone(), value);
                    }
                }
                if let Some(text) = text {
                    examples.push(Example { text, params, show });
                }
            }
        }
        let mut steps = Vec::new();
        let mut step_show: Vec<Vec<SceneState>> = Vec::new();
        if let Some(list) = m
            .get("solution_steps")
            .and_then(|v| self.array(v, &at.child("solution_steps"), 1, MAX_SOLUTION_STEPS))
        {
            for (i, s) in list.iter().enumerate() {
                let sat = at.child("solution_steps").idx(i);
                // A step is its text, or the text with what the model marks beside it.
                let (t, show) = match s.as_object() {
                    Some(sm) => {
                        self.fields(sm, &sat, &["text"], &["show"]);
                        let show = match sm.get("show") {
                            Some(v) => self.shown(v, &sat.child("show"), kind),
                            None => Vec::new(),
                        };
                        (sm.get("text"), show)
                    }
                    None => (Some(s), Vec::new()),
                };
                if let Some(s) = t.and_then(|t| text(self, t, &sat, &step_names)) {
                    steps.push(s);
                    step_show.push(show);
                }
            }
        }
        if step_show.iter().all(Vec::is_empty) {
            step_show.clear();
        }
        let each = match (m.get("each"), names) {
            (Some(v), Some((names, shapes, sides))) => {
                self.each(v, &at.child("each"), names, shapes, sides)
            }
            _ => None,
        };
        (self.count() == before).then_some(Ladder {
            focus,
            examples,
            steps,
            step_show,
            each,
        })
    }

    /// The states a step or an example marks on the model of kind `kind`.
    fn shown(&mut self, v: &Value, at: &Loc, kind: Option<SceneKind>) -> Vec<SceneState> {
        let Some(kind) = kind else {
            self.push(
                at,
                IssueKind::StagingInvalid {
                    detail: "`show` needs a model: a scene of the task or `model`",
                },
            );
            return Vec::new();
        };
        let Some(list) = self.array(v, at, 1, MAX_SHOWN_STATES) else {
            return Vec::new();
        };
        list.iter()
            .enumerate()
            .filter_map(|(i, s)| self.scene_state(s, &at.idx(i), kind))
            .collect()
    }

    /// The per-item steps of a family: `{"of", "derive", "above", "below", "on"}`.
    fn each(
        &mut self,
        v: &Value,
        at: &Loc,
        names: &[&str],
        shapes: &BTreeMap<String, Shape>,
        sides: bool,
    ) -> Option<Each> {
        let before = self.count();
        let m = self.object(v, at)?;
        self.fields(m, at, &["of", "above", "below"], &["derive", "on"]);
        if !sides {
            self.push(
                at,
                IssueKind::StagingInvalid {
                    detail: "per-item steps belong to an ordering with a separator",
                },
            );
        }
        let of = m
            .get("of")
            .and_then(|v| self.param_ref(v, &at.child("of"), shapes, Shape::List));
        let mut derive = BTreeMap::new();
        if let Some(dm) = m
            .get("derive")
            .and_then(|v| self.object(v, &at.child("derive")))
        {
            for (k, f) in dm {
                let dat = at.child("derive").key(k);
                if names.contains(&k.as_str()) || ["x", "item"].contains(&k.as_str()) {
                    self.push(&dat, IssueKind::DuplicateEntry { id: truncate(k) });
                }
                if let Some(f) = self.named(f, &dat, ItemFn::named) {
                    derive.insert(k.clone(), f);
                }
            }
        }
        let mut item_names: Vec<&str> = names.to_vec();
        item_names.extend(["x", "item"]);
        item_names.extend(derive.keys().map(String::as_str));
        let side = |c: &mut Checker, field: &'static str| {
            m.get(field)
                .and_then(|v| c.template(v, &at.child(field), &item_names))
        };
        let above = side(self, "above");
        let below = side(self, "below");
        let on = side(self, "on");
        (self.count() == before).then_some(()).and(Some(Each {
            of: of?,
            derive: derive.clone(),
            above: above?,
            below: below?,
            on,
        }))
    }

    /// The fields that say what a task or a family is for. `names` as in
    /// [`Checker::ladder`].
    fn meta(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
        names: Option<(&[&str], &BTreeMap<String, Shape>, bool)>,
    ) -> Option<Meta> {
        let before = self.count();
        let skill = m.get("skill").and_then(|v| self.id(v, &at.child("skill")));
        let objective = m
            .get("objective")
            .and_then(|v| self.named(v, &at.child("objective"), Objective::named));
        let interaction = m
            .get("interaction")
            .and_then(|v| self.named(v, &at.child("interaction"), Interaction::named));
        let grading = m
            .get("evidence")
            .and_then(|v| self.named(v, &at.child("evidence"), Grading::named));
        let role = m
            .get("role")
            .and_then(|v| self.named(v, &at.child("role"), Role::named))
            .unwrap_or_default();
        let mut open = BTreeSet::new();
        if let Some(list) = m
            .get("open")
            .and_then(|v| self.array(v, &at.child("open"), 0, Capability::ALL.len()))
        {
            for (i, c) in list.iter().enumerate() {
                let cat = at.child("open").idx(i);
                if let Some(c) = self.named(c, &cat, Capability::named)
                    && !open.insert(c)
                {
                    self.push(
                        &cat,
                        IssueKind::DuplicateEntry {
                            id: c.name().to_owned(),
                        },
                    );
                }
            }
        }
        let context = m
            .get("context")
            .and_then(|v| self.id(v, &at.child("context")));
        // A reserve task names its situation; nothing else has one.
        if (role == Role::Reserve) != m.contains_key("context") {
            self.push(&at.child("context"), IssueKind::ReserveContext);
        }
        // The model explanations are shown on: the scene of the task, or `model` when
        // the task has no scene of its own.
        let scene_kind = m
            .get("scene")
            .and_then(|s| s.get("kind"))
            .and_then(Value::as_str)
            .and_then(SceneKind::from_name);
        let model = m
            .get("model")
            .and_then(|v| self.named(v, &at.child("model"), SceneKind::from_name));
        if m.contains_key("model") && m.contains_key("scene") {
            self.push(
                &at.child("model"),
                IssueKind::StagingInvalid {
                    detail: "a task with a scene has no `model`",
                },
            );
        }
        let kind = scene_kind.or(model);
        let ladder = match m.get("ladder") {
            None => Some(Ladder::default()),
            Some(v) => self.ladder(v, &at.child("ladder"), names, kind),
        };
        let mut intro = Vec::new();
        if let Some(list) = m
            .get("intro")
            .and_then(|v| self.array(v, &at.child("intro"), 1, MAX_INTRO_STEPS))
        {
            for (i, s) in list.iter().enumerate() {
                let sat = at.child("intro").idx(i);
                let Some(sm) = self.object(s, &sat) else {
                    continue;
                };
                self.fields(sm, &sat, &["text"], &["show"]);
                let text = sm
                    .get("text")
                    .and_then(|v| self.text(v, &sat.child("text"), MAX_INTRO_TEXT_CHARS));
                let show = match sm.get("show") {
                    Some(v) => self.shown(v, &sat.child("show"), kind),
                    None => Vec::new(),
                };
                if let Some(text) = text {
                    intro.push(Step { text, show });
                }
            }
        }
        let predict = interaction == Some(Interaction::Predict);
        let observe = match m.get("observe") {
            None => None,
            Some(_) if !predict || scene_kind.is_none() => {
                self.push(
                    &at.child("observe"),
                    IssueKind::StagingInvalid {
                        detail: "`observe` belongs to a prediction on a model scene",
                    },
                );
                None
            }
            Some(v) => scene_kind.and_then(|k| self.scene_state(v, &at.child("observe"), k)),
        };
        // The observation shows something new only away from the start.
        if let (Some(o), Some(start)) = (
            &observe,
            m.get("scene")
                .and_then(|s| s.get("params"))
                .zip(scene_kind)
                .and_then(|(p, k)| {
                    let values: Option<Vec<f64>> =
                        p.as_array()?.iter().map(Value::as_f64).collect();
                    SceneState::from_f64(k, &values?).ok()
                }),
        ) && o.equivalent(&start)
        {
            self.push(
                &at.child("observe"),
                IssueKind::StagingInvalid {
                    detail: "the observed state is the start state",
                },
            );
        }
        let optional = m
            .get("optional")
            .and_then(|v| self.boolean(v, &at.child("optional")))
            .unwrap_or(false);
        if optional && role != Role::Lesson {
            self.push(
                &at.child("optional"),
                IssueKind::StagingInvalid {
                    detail: "only a lesson task is optional",
                },
            );
        }
        (self.count() == before).then(|| Meta {
            skill,
            objective: objective.unwrap_or_default(),
            interaction: interaction.unwrap_or_default(),
            grading: grading.unwrap_or_default(),
            role,
            open: open.into_iter().collect(),
            context,
            ladder: ladder.unwrap_or_default(),
            instance: None,
            model,
            intro,
            observe,
            optional,
        })
    }

    /// The schema 3 fields of a task.
    pub(super) fn task_meta(&mut self, m: &Map<String, Value>, at: &Loc) -> Option<Meta> {
        self.meta(m, at, None)
    }

    /// `{"name": …, "of": …, "args": [one parameter]}` with the expected oracle name.
    fn oracle(
        &mut self,
        v: &Value,
        at: &Loc,
        name: &'static str,
        shapes: &BTreeMap<String, Shape>,
        shape: Shape,
    ) -> Option<(Measure, String)> {
        let before = self.count();
        let m = self.object(v, at)?;
        self.fields(m, at, &["name", "of", "args"], &[]);
        if let Some(n) = m.get("name") {
            self.named(n, &at.child("name"), |s| (s == name).then_some(()));
        }
        let by = m
            .get("of")
            .and_then(|v| self.named(v, &at.child("of"), Measure::named));
        let of = m
            .get("args")
            .and_then(|v| self.array(v, &at.child("args"), 1, 1))
            .and_then(|a| a.first())
            .and_then(|v| self.param_ref(v, &at.child("args").idx(0), shapes, shape));
        (self.count() == before).then_some(()).and(by.zip(of))
    }

    /// The name of a parameter of the given shape.
    fn param_ref(
        &mut self,
        v: &Value,
        at: &Loc,
        shapes: &BTreeMap<String, Shape>,
        shape: Shape,
    ) -> Option<String> {
        let s = self.string(v, at)?;
        if shapes.get(s) == Some(&shape) {
            Some(s.to_owned())
        } else {
            self.push(at, IssueKind::UnknownName { name: truncate(s) });
            None
        }
    }

    fn answer_spec(
        &mut self,
        v: &Value,
        at: &Loc,
        shapes: &BTreeMap<String, Shape>,
        part: bool,
    ) -> Option<AnswerSpec> {
        let before = self.count();
        let m = self.object(v, at)?;
        let kind = m
            .get("kind")
            .and_then(|k| self.string(k, &at.child("kind")));
        let spec = match kind {
            Some("sequence") if !part => {
                self.fields(m, at, &["kind", "oracle", "item"], &["separator"]);
                let oracle = m.get("oracle").and_then(|v| {
                    self.oracle(v, &at.child("oracle"), "order_by", shapes, Shape::List)
                });
                let item = m
                    .get("item")
                    .and_then(|v| self.text(v, &at.child("item"), super::bounds::MAX_OPTION_CHARS));
                if item.as_ref().is_some_and(|i| i.matches("{}").count() != 1) {
                    self.push(
                        &at.child("item"),
                        IssueKind::TemplateInvalid {
                            detail: "an item text needs exactly one {}".to_owned(),
                        },
                    );
                }
                let separator = m.get("separator").and_then(|v| {
                    let sat = at.child("separator");
                    let sm = self.object(v, &sat)?;
                    self.fields(sm, &sat, &["key", "text", "value"], &[]);
                    let key = sm.get("key").and_then(|v| self.id(v, &sat.child("key")));
                    let text = sm.get("text").and_then(|v| {
                        self.text(v, &sat.child("text"), super::bounds::MAX_OPTION_CHARS)
                    });
                    let value = sm
                        .get("value")
                        .and_then(|v| self.param_int(v, &sat.child("value")));
                    Some(Separator {
                        key: key?,
                        text: text?,
                        value: value?,
                    })
                });
                oracle
                    .zip(item)
                    .map(|((by, of), item)| AnswerSpec::Sequence {
                        by,
                        of,
                        item,
                        separator,
                    })
            }
            Some("choice") => {
                self.fields(m, at, &["kind", "oracle", "options", "signs"], &[]);
                let oracle = m.get("oracle").and_then(|v| {
                    self.oracle(v, &at.child("oracle"), "sign_of", shapes, Shape::Int)
                });
                let options: Option<Vec<ChoiceOption>> = m
                    .get("options")
                    .and_then(|v| self.options(v, &at.child("options")))
                    .and_then(|(o, clean)| clean.then_some(o));
                let signs = m.get("signs").and_then(|v| {
                    let sat = at.child("signs");
                    let sm = self.object(v, &sat)?;
                    self.fields(sm, &sat, &["negative", "positive"], &["zero"]);
                    let key = |c: &mut Checker, name: &'static str| {
                        let v = sm.get(name)?;
                        let s = c.string(v, &sat.child(name))?;
                        if options
                            .as_ref()
                            .is_some_and(|o| !o.iter().any(|o| o.key == s))
                        {
                            c.push(&sat.child(name), IssueKind::UnknownKey { key: truncate(s) });
                            return None;
                        }
                        Some(s.to_owned())
                    };
                    let negative = key(self, "negative");
                    let zero = key(self, "zero");
                    let positive = key(self, "positive");
                    let (negative, positive) = (negative?, positive?);
                    // Each sign has its own option.
                    if negative == positive
                        || zero
                            .as_ref()
                            .is_some_and(|z| z == &negative || z == &positive)
                    {
                        self.push(
                            &sat,
                            IssueKind::DuplicateEntry {
                                id: positive.clone(),
                            },
                        );
                        return None;
                    }
                    Some((negative, zero, positive))
                });
                match (oracle, options, signs) {
                    (Some((by, of)), Some(options), Some((negative, zero, positive))) => {
                        Some(AnswerSpec::Sign {
                            by,
                            of,
                            options,
                            negative,
                            zero,
                            positive,
                        })
                    }
                    _ => None,
                }
            }
            Some("integer") => {
                self.fields(m, at, &["kind", "param"], &[]);
                m.get("param")
                    .and_then(|v| self.param_ref(v, &at.child("param"), shapes, Shape::Int))
                    .map(|of| AnswerSpec::Integer { of })
            }
            Some("composite") if !part => {
                self.fields(m, at, &["kind", "parts"], &[]);
                let mut parts: Vec<PartSpec> = Vec::new();
                if let Some(list) = m
                    .get("parts")
                    .and_then(|v| self.array(v, &at.child("parts"), 2, MAX_ANSWER_PARTS))
                {
                    for (i, p) in list.iter().enumerate() {
                        let pat = at.child("parts").idx(i);
                        let Some(pm) = self.object(p, &pat) else {
                            continue;
                        };
                        self.fields(pm, &pat, &["name", "label", "answer"], &["given"]);
                        let name = pm.get("name").and_then(|v| self.id(v, &pat.child("name")));
                        if let Some(n) = &name
                            && parts.iter().any(|p| &p.name == n)
                        {
                            self.push(
                                &pat.child("name"),
                                IssueKind::DuplicateEntry { id: n.clone() },
                            );
                        }
                        let label = pm
                            .get("label")
                            .and_then(|v| self.text(v, &pat.child("label"), MAX_TITLE_CHARS));
                        let given = pm
                            .get("given")
                            .and_then(|v| self.boolean(v, &pat.child("given")))
                            .unwrap_or(false);
                        let answer = pm
                            .get("answer")
                            .and_then(|v| self.answer_spec(v, &pat.child("answer"), shapes, true));
                        if let (Some(name), Some(label), Some(answer)) = (name, label, answer) {
                            parts.push(PartSpec {
                                name,
                                label,
                                given,
                                answer,
                            });
                        }
                    }
                }
                Some(AnswerSpec::Composite { parts })
            }
            Some(other) => {
                self.push(
                    &at.child("kind"),
                    IssueKind::UnknownAnswerKind {
                        kind: truncate(other),
                    },
                );
                None
            }
            None => {
                if !m.contains_key("kind") {
                    self.push(
                        &at.child("kind"),
                        IssueKind::MissingField {
                            field: "kind".to_owned(),
                        },
                    );
                }
                None
            }
        };
        (self.count() == before).then_some(()).and(spec)
    }

    fn family(&mut self, v: &Value, at: &Loc) -> Option<Family> {
        let before = self.count();
        let m = self.object(v, at)?;
        self.fields(
            m,
            at,
            &[
                "id",
                "skill",
                "title",
                "params",
                "variant_key",
                "prompt",
                "hint",
                "answer",
            ],
            &[
                "primary",
                "derive",
                "objective",
                "interaction",
                "evidence",
                "role",
                "open",
                "context",
                "ladder",
                "model",
                "legacy_ids",
            ],
        );
        let id = m.get("id").and_then(|v| {
            let iat = at.child("id");
            let id = self.id(v, &iat)?;
            if id.len() > MAX_FAMILY_ID_LEN {
                self.push(
                    &iat,
                    IssueKind::FamilyIdTooLong {
                        len: id.len(),
                        max: MAX_FAMILY_ID_LEN,
                    },
                );
                return None;
            }
            Some(id)
        });
        let primary = m
            .get("primary")
            .and_then(|v| self.boolean(v, &at.child("primary")))
            .unwrap_or(false);
        let title = m
            .get("title")
            .and_then(|v| self.text(v, &at.child("title"), MAX_TITLE_CHARS));

        // Enumerated parameters.
        let mut params: BTreeMap<String, Vec<ParamValue>> = BTreeMap::new();
        let mut shapes: BTreeMap<String, Shape> = BTreeMap::new();
        let mut count: usize = 1;
        if let Some(pm) = m
            .get("params")
            .and_then(|v| self.object(v, &at.child("params")))
        {
            let pat = at.child("params");
            if pm.is_empty() {
                self.push(&pat, IssueKind::TooFewItems { min: 1, count: 0 });
            }
            if pm.len() > MAX_FAMILY_PARAMS {
                self.push(
                    &pat,
                    IssueKind::TooManyItems {
                        max: MAX_FAMILY_PARAMS,
                        count: pm.len(),
                    },
                );
            }
            for (name, spec) in pm.iter().take(MAX_FAMILY_PARAMS) {
                let nat = pat.key(name);
                if crate::model::check_id(name).is_err() || ANSWER_NAMES.contains(&name.as_str()) {
                    self.push(
                        &nat,
                        IssueKind::InvalidKey {
                            key: truncate(name),
                        },
                    );
                    continue;
                }
                let Some(sm) = self.object(spec, &nat) else {
                    continue;
                };
                self.fields(sm, &nat, &["values"], &[]);
                let Some(list) = sm
                    .get("values")
                    .and_then(|v| self.array(v, &nat.child("values"), 1, MAX_FAMILY_INSTANCES))
                else {
                    continue;
                };
                let mut values: Vec<ParamValue> = Vec::new();
                for (i, x) in list.iter().enumerate() {
                    let xat = nat.child("values").idx(i);
                    let Some(x) = self.param_value(x, &xat) else {
                        continue;
                    };
                    if values.contains(&x) {
                        self.push(
                            &xat,
                            IssueKind::DuplicateEntry {
                                id: truncate(&list[i].to_string()),
                            },
                        );
                    } else if values.first().is_some_and(|f| {
                        matches!(f, ParamValue::Int(_)) != matches!(x, ParamValue::Int(_))
                    }) {
                        self.push(
                            &xat,
                            IssueKind::WrongType {
                                expected: "the kind of the first value",
                            },
                        );
                    } else {
                        values.push(x);
                    }
                }
                if let Some(first) = values.first() {
                    shapes.insert(
                        name.clone(),
                        match first {
                            ParamValue::Int(_) => Shape::Int,
                            ParamValue::List(_) => Shape::List,
                        },
                    );
                    count = count.saturating_mul(values.len());
                    params.insert(name.clone(), values);
                }
            }
            if count > MAX_FAMILY_INSTANCES {
                self.push(
                    &pat,
                    IssueKind::FamilyTooLarge {
                        count,
                        max: MAX_FAMILY_INSTANCES,
                    },
                );
            }
        }

        let enumerated = shapes.clone();
        // Derived parameters: a named function of enumerated whole numbers.
        let mut derive: BTreeMap<String, DeriveSpec> = BTreeMap::new();
        if let Some(dm) = m
            .get("derive")
            .and_then(|v| self.object(v, &at.child("derive")))
        {
            let dat = at.child("derive");
            for (name, spec) in dm.iter().take(MAX_FAMILY_PARAMS) {
                let nat = dat.key(name);
                if crate::model::check_id(name).is_err()
                    || ANSWER_NAMES.contains(&name.as_str())
                    || enumerated.contains_key(name)
                {
                    self.push(
                        &nat,
                        IssueKind::InvalidKey {
                            key: truncate(name),
                        },
                    );
                    continue;
                }
                let Some(sm) = self.object(spec, &nat) else {
                    continue;
                };
                self.fields(sm, &nat, &["name", "args"], &[]);
                let by = sm
                    .get("name")
                    .and_then(|v| self.named(v, &nat.child("name"), Derive::named));
                let arity = by.map_or(MAX_FAMILY_PARAMS, Derive::arity);
                let args: Option<Vec<String>> = sm
                    .get("args")
                    .and_then(|v| self.array(v, &nat.child("args"), arity, arity))
                    .map(|list| {
                        list.iter()
                            .enumerate()
                            .filter_map(|(i, a)| {
                                self.param_ref(
                                    a,
                                    &nat.child("args").idx(i),
                                    &enumerated,
                                    Shape::Int,
                                )
                            })
                            .collect()
                    });
                if let (Some(by), Some(args)) = (by, args)
                    && args.len() == by.arity()
                {
                    shapes.insert(name.clone(), Shape::Int);
                    derive.insert(name.clone(), DeriveSpec { by, args });
                }
            }
            if params.len() + dm.len() > MAX_FAMILY_PARAMS {
                self.push(
                    &dat,
                    IssueKind::TooManyItems {
                        max: MAX_FAMILY_PARAMS,
                        count: params.len() + dm.len(),
                    },
                );
            }
        }

        let variant_key = m.get("variant_key").and_then(|v| {
            let vat = at.child("variant_key");
            if v.is_array() {
                let list = self.array(v, &vat, 1, MAX_FAMILY_PARAMS)?;
                let names: Vec<String> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(i, n)| {
                        let s = self.string(n, &vat.idx(i))?;
                        if list[..i].contains(n) {
                            self.push(&vat.idx(i), IssueKind::DuplicateEntry { id: truncate(s) });
                            None
                        } else if shapes.contains_key(s) {
                            Some(s.to_owned())
                        } else {
                            self.push(&vat.idx(i), IssueKind::UnknownName { name: truncate(s) });
                            None
                        }
                    })
                    .collect();
                (names.len() == list.len()).then_some(VariantKey::Params(names))
            } else {
                let vm = self.object(v, &vat)?;
                self.fields(vm, &vat, &["name", "args"], &[]);
                let by = vm
                    .get("name")
                    .and_then(|v| self.named(v, &vat.child("name"), Normalize::named));
                let of = vm
                    .get("args")
                    .and_then(|v| self.array(v, &vat.child("args"), 1, 1))
                    .and_then(|a| a.first())
                    .and_then(|v| {
                        self.param_ref(v, &vat.child("args").idx(0), &shapes, Shape::List)
                    });
                by.zip(of).map(|(by, of)| VariantKey::Normalized { by, of })
            }
        });

        let names: Vec<&str> = shapes.keys().map(String::as_str).collect();
        let prompt = m
            .get("prompt")
            .and_then(|v| self.template(v, &at.child("prompt"), &names));
        let hint = m
            .get("hint")
            .and_then(|v| self.template(v, &at.child("hint"), &names));
        let answer = m
            .get("answer")
            .and_then(|v| self.answer_spec(v, &at.child("answer"), &shapes, false));
        let sides = matches!(
            answer,
            Some(AnswerSpec::Sequence {
                separator: Some(_),
                ..
            })
        );
        let meta = self.meta(m, at, Some((&names, &enumerated, sides)));
        // The parameter a typed answer reads is shown only by the steps of the solution.
        if let Some(spec) = &answer {
            let mut read: Vec<&str> = Vec::new();
            answer_params(spec, &mut read);
            let ladder = m.get("ladder");
            let mut texts: Vec<(Loc, &Value)> = Vec::new();
            for field in ["prompt", "hint"] {
                if let Some(v) = m.get(field) {
                    texts.push((at.child(field), v));
                }
            }
            if let Some(v) = ladder.and_then(|l| l.get("focus")) {
                texts.push((at.child("ladder").child("focus"), v));
            }
            if let Some(list) = ladder
                .and_then(|l| l.get("examples"))
                .and_then(Value::as_array)
            {
                for (i, e) in list.iter().enumerate() {
                    if let Some(v) = e.get("text") {
                        texts.push((at.child("ladder").child("examples").idx(i).child("text"), v));
                    }
                }
            }
            for (tat, v) in texts {
                let used = v
                    .as_str()
                    .and_then(|t| template_names(t).ok())
                    .unwrap_or_default();
                if let Some(name) = used.into_iter().find(|n| read.contains(n)) {
                    self.push(
                        &tat,
                        IssueKind::TemplateInvalid {
                            detail: format!(
                                "\"{name}\" is the answer: only a solution step may show it"
                            ),
                        },
                    );
                }
            }
        }
        // A reserve check is a task an author wrote, never a generated instance.
        if meta.as_ref().is_some_and(|m| m.role == Role::Reserve) {
            self.push(
                &at.child("role"),
                IssueKind::UnknownName {
                    name: Role::Reserve.name().to_owned(),
                },
            );
        }
        let mut legacy_ids: Vec<TaskId> = Vec::new();
        if let Some(list) = m
            .get("legacy_ids")
            .and_then(|v| self.array(v, &at.child("legacy_ids"), 0, crate::limits::MAX_TASKS))
        {
            for (i, l) in list.iter().enumerate() {
                let lat = at.child("legacy_ids").idx(i);
                if let Some(Ok(id)) = self.id(l, &lat).map(TaskId::new) {
                    if legacy_ids.contains(&id) {
                        self.push(
                            &lat,
                            IssueKind::DuplicateEntry {
                                id: id.as_str().to_owned(),
                            },
                        );
                    }
                    legacy_ids.push(id);
                }
            }
        }
        if self.count() != before {
            return None;
        }
        Some(Family {
            id: id?,
            primary,
            title: title?,
            params,
            derive,
            variant_key: variant_key?,
            prompt: prompt?,
            hint: hint?,
            answer: answer?,
            meta: meta?,
            legacy_ids,
        })
    }

    fn rule(&mut self, v: &Value, at: &Loc) -> Option<Rule> {
        let m = self.object(v, at)?;
        match m.get("name").and_then(Value::as_str) {
            Some("abs") => {
                self.fields(m, at, &["name"], &[]);
                Some(Rule::Abs)
            }
            Some("offset") => {
                self.fields(m, at, &["name", "by"], &[]);
                let by = self.param_int(m.get("by")?, &at.child("by"))?;
                Some(Rule::Offset { by })
            }
            Some("measure") => {
                self.fields(m, at, &["name", "of"], &[]);
                let of = self.named(m.get("of")?, &at.child("of"), Measure::named)?;
                Some(Rule::Measure { of })
            }
            _ => {
                self.fields(m, at, &["name"], &[]);
                if let Some(n) = m.get("name") {
                    self.named(n, &at.child("name"), |_| None::<()>);
                }
                None
            }
        }
    }
}

/// Reads and cross-checks `skills`, `hypotheses` and `families`, and the skill of
/// every task. Issues go to `c`; the result is complete only when none was added.
pub(super) fn extras(c: &mut Checker, m: &Map<String, Value>, tasks: &[TaskParts]) -> Extras {
    let root = Loc::root();
    let mut out = Extras::default();

    // Skills.
    let mut skill_at: BTreeMap<String, usize> = BTreeMap::new();
    let mut requires: Vec<Vec<(usize, String)>> = Vec::new();
    if let Some(list) = m
        .get("skills")
        .and_then(|v| c.array(v, &root.child("skills"), 1, MAX_SKILLS))
    {
        for (i, s) in list.iter().enumerate() {
            let at = root.child("skills").idx(i);
            requires.push(Vec::new());
            let Some(sm) = c.object(s, &at) else {
                out.skills.push(Skill {
                    id: String::new(),
                    title: String::new(),
                    requires: Vec::new(),
                });
                continue;
            };
            c.fields(sm, &at, &["id", "title"], &["requires"]);
            let id = sm.get("id").and_then(|v| c.id(v, &at.child("id")));
            if let Some(id) = &id {
                if skill_at.contains_key(id) {
                    c.push(
                        &at.child("id"),
                        IssueKind::DuplicateEntry { id: id.clone() },
                    );
                } else {
                    skill_at.insert(id.clone(), i);
                }
            }
            let title = sm
                .get("title")
                .and_then(|v| c.text(v, &at.child("title"), MAX_TITLE_CHARS));
            if let Some(list) = sm
                .get("requires")
                .and_then(|v| c.array(v, &at.child("requires"), 0, MAX_SKILLS))
            {
                for (k, r) in list.iter().enumerate() {
                    if let Some(r) = c.id(r, &at.child("requires").idx(k)) {
                        if requires[i].iter().any(|(_, known)| known == &r)
                            || Some(&r) == id.as_ref()
                        {
                            c.push(
                                &at.child("requires").idx(k),
                                IssueKind::DuplicateEntry { id: r },
                            );
                        } else {
                            requires[i].push((k, r));
                        }
                    }
                }
            }
            out.skills.push(Skill {
                id: id.unwrap_or_default(),
                title: title.unwrap_or_default(),
                requires: requires[i].iter().map(|(_, r)| r.clone()).collect(),
            });
        }
    }
    let n = out.skills.len();
    let mut edges = vec![Vec::new(); n];
    let mut broken = vec![false; n];
    for (i, list) in requires.iter().enumerate() {
        for (k, r) in list {
            match skill_at.get(r) {
                Some(&j) => edges[i].push(j),
                None => {
                    broken[i] = true;
                    c.push(
                        &root.child("skills").idx(i).child("requires").idx(*k),
                        IssueKind::UnknownSkill { id: truncate(r) },
                    );
                }
            }
        }
    }
    for cycle in graph::analyze(&edges, &broken, &[]).cycles {
        c.push(
            &root.child("skills").idx(cycle[0]).child("requires"),
            IssueKind::PrerequisiteCycle {
                tasks: cycle.iter().map(|&i| out.skills[i].id.clone()).collect(),
            },
        );
    }
    let known_skill = |c: &mut Checker, skill: Option<&String>, at: &Loc| {
        if let Some(s) = skill
            && !skill_at.contains_key(s)
        {
            c.push(at, IssueKind::UnknownSkill { id: truncate(s) });
        }
    };
    for (i, t) in tasks.iter().enumerate() {
        if let Some(t) = &t.task {
            known_skill(c, t.meta.skill.as_ref(), &Loc::task(i).child("skill"));
        }
    }

    // A reserve task stands alone: nothing leads to it, and it is not a goal.
    let reserve: BTreeSet<&str> = tasks
        .iter()
        .filter(|t| {
            t.task
                .as_ref()
                .is_some_and(|t| t.meta.role == Role::Reserve)
        })
        .filter_map(|t| t.id.as_deref())
        .collect();
    for (i, t) in tasks.iter().enumerate() {
        for (k, r) in t.requires.iter().enumerate() {
            if reserve.contains(r.as_str()) {
                c.push(
                    &Loc::task(i).child("requires").idx(k),
                    IssueKind::ReserveReferenced { id: r.clone() },
                );
            }
        }
    }
    if let Some(goals) = m.get("goals").and_then(Value::as_array) {
        for (k, g) in goals.iter().enumerate() {
            if let Some(g) = g.as_str().filter(|g| reserve.contains(g)) {
                c.push(
                    &root.child("goals").idx(k),
                    IssueKind::ReserveReferenced { id: g.to_owned() },
                );
            }
        }
    }

    // Families.
    let task_ids: BTreeSet<&str> = tasks.iter().filter_map(|t| t.id.as_deref()).collect();
    let mut primary: BTreeSet<String> = BTreeSet::new();
    let mut legacy: BTreeSet<TaskId> = BTreeSet::new();
    if let Some(list) = m
        .get("families")
        .and_then(|v| c.array(v, &root.child("families"), 0, MAX_FAMILIES))
    {
        for (i, f) in list.iter().enumerate() {
            let at = root.child("families").idx(i);
            let Some(f) = c.family(f, &at) else { continue };
            known_skill(c, f.meta.skill.as_ref(), &at.child("skill"));
            if out.families.iter().any(|o| o.id == f.id) || task_ids.contains(f.id.as_str()) {
                c.push(
                    &at.child("id"),
                    IssueKind::DuplicateEntry { id: f.id.clone() },
                );
            }
            // One primary form per skill: levels and the card are counted on it.
            if f.primary
                && let Some(s) = &f.meta.skill
                && !primary.insert(s.clone())
            {
                c.push(
                    &at.child("primary"),
                    IssueKind::DuplicateEntry { id: s.clone() },
                );
            }
            // An old task's history belongs to one family.
            for (k, l) in f.legacy_ids.iter().enumerate() {
                // And it is a task of an earlier revision, never one of this pack.
                if !legacy.insert(l.clone()) || task_ids.contains(l.as_str()) {
                    c.push(
                        &at.child("legacy_ids").idx(k),
                        IssueKind::DuplicateEntry {
                            id: l.as_str().to_owned(),
                        },
                    );
                }
            }
            out.families.push(f);
        }
    }

    // Hypotheses.
    if let Some(list) = m
        .get("hypotheses")
        .and_then(|v| c.array(v, &root.child("hypotheses"), 0, MAX_HYPOTHESES))
    {
        for (i, h) in list.iter().enumerate() {
            let at = root.child("hypotheses").idx(i);
            let before = c.count();
            let Some(hm) = c.object(h, &at) else { continue };
            c.fields(
                hm,
                &at,
                &["tag", "skill", "contrast_prompt"],
                &["rule", "probe"],
            );
            let tag = hm.get("tag").and_then(|v| c.id(v, &at.child("tag")));
            if let Some(t) = &tag
                && out.hypotheses.iter().any(|o| &o.tag == t)
            {
                c.push(
                    &at.child("tag"),
                    IssueKind::DuplicateEntry { id: t.clone() },
                );
            }
            let skill = hm.get("skill").and_then(|v| c.id(v, &at.child("skill")));
            known_skill(c, skill.as_ref(), &at.child("skill"));
            let contrast_prompt = hm
                .get("contrast_prompt")
                .and_then(|v| c.text(v, &at.child("contrast_prompt"), MAX_TEXT_CHARS));
            // Exactly one way to find the cases that tell the rule apart.
            if hm.contains_key("rule") == hm.contains_key("probe") {
                c.push(
                    &at,
                    IssueKind::OneOfFields {
                        fields: "rule, probe",
                    },
                );
            }
            let rule = hm.get("rule").and_then(|v| c.rule(v, &at.child("rule")));
            let mut probe: Vec<TaskId> = Vec::new();
            if let Some(list) = hm
                .get("probe")
                .and_then(|v| c.array(v, &at.child("probe"), 2, crate::limits::MAX_TASKS))
            {
                for (k, p) in list.iter().enumerate() {
                    let pat = at.child("probe").idx(k);
                    let Some(p) = c.id(p, &pat) else { continue };
                    if reserve.contains(p.as_str()) {
                        c.push(&pat, IssueKind::ReserveReferenced { id: p });
                    } else if !task_ids.contains(p.as_str()) {
                        c.push(&pat, IssueKind::UnknownTask { id: truncate(&p) });
                    } else if let Ok(id) = TaskId::new(p) {
                        if probe.contains(&id) {
                            c.push(
                                &pat,
                                IssueKind::DuplicateEntry {
                                    id: id.as_str().to_owned(),
                                },
                            );
                        }
                        probe.push(id);
                    }
                }
            }
            if c.count() == before
                && let (Some(tag), Some(skill), Some(contrast_prompt)) =
                    (tag, skill, contrast_prompt)
            {
                out.hypotheses.push(Hypothesis {
                    tag,
                    skill,
                    contrast_prompt,
                    rule,
                    probe,
                });
            }
        }
    }
    out
}

/// Builds every instance of every family, sorted by identifier. An instance that
/// cannot be built, a primary instance that agrees with a wrong rule and an identifier
/// that is taken are issues at the family's `params`.
pub(super) fn instances(c: &mut Checker, extras: &Extras, tasks: &[TaskParts]) -> Vec<Task> {
    let mut taken: BTreeSet<String> = tasks.iter().filter_map(|t| t.id.clone()).collect();
    let mut out: Vec<Task> = Vec::new();
    // Counted before anything is built: the product of the list lengths.
    let total = extras.families.iter().fold(0usize, |acc, f| {
        acc.saturating_add(
            f.params
                .values()
                .fold(1usize, |n, values| n.saturating_mul(values.len())),
        )
    });
    if total > MAX_PACK_INSTANCES {
        c.push(
            &Loc::root().child("families"),
            IssueKind::FamilyTooLarge {
                count: total,
                max: MAX_PACK_INSTANCES,
            },
        );
        return out;
    }
    // The old identifier of a family is not a family or an instance of this pack.
    let family_ids: BTreeSet<&str> = extras.families.iter().map(|f| f.id.as_str()).collect();
    for (i, f) in extras.families.iter().enumerate() {
        for (k, l) in f.legacy_ids.iter().enumerate() {
            if family_ids.contains(l.as_str()) {
                c.push(
                    &Loc::root()
                        .child("families")
                        .idx(i)
                        .child("legacy_ids")
                        .idx(k),
                    IssueKind::DuplicateEntry {
                        id: l.as_str().to_owned(),
                    },
                );
            }
        }
    }
    for (i, f) in extras.families.iter().enumerate() {
        let at = Loc::root().child("families").idx(i).child("params");
        match f.instances(&extras.hypotheses) {
            Err(InstanceError::Undefined { params, detail }) => c.push(
                &at,
                IssueKind::InstanceUndefined {
                    params: truncate(&params),
                    detail,
                },
            ),
            Err(InstanceError::NotDistinguishing { params, tag }) => c.push(
                &at,
                IssueKind::InstanceNotDistinguishing {
                    params: truncate(&params),
                    tag,
                },
            ),
            Ok(list) => {
                for t in list {
                    if taken.insert(t.id.as_str().to_owned()) {
                        out.push(t);
                    } else {
                        c.push(
                            &at,
                            IssueKind::InstanceCollision {
                                id: t.id.as_str().to_owned(),
                            },
                        );
                    }
                }
            }
        }
    }
    // No old identifier names an instance either.
    for (i, f) in extras.families.iter().enumerate() {
        for (k, l) in f.legacy_ids.iter().enumerate() {
            if out.iter().any(|t| &t.id == l) {
                c.push(
                    &Loc::root()
                        .child("families")
                        .idx(i)
                        .child("legacy_ids")
                        .idx(k),
                    IssueKind::InstanceCollision {
                        id: l.as_str().to_owned(),
                    },
                );
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

// -------------------------------------------------------------------- canonical form

fn names<T: Copy>(values: &[T], name: impl Fn(T) -> &'static str) -> Value {
    values.iter().map(|v| Value::from(name(*v))).collect()
}

fn param_value(v: &ParamValue) -> Value {
    match v {
        ParamValue::Int(n) => Value::from(*n),
        ParamValue::List(l) => l.iter().map(|n| Value::from(*n)).collect(),
    }
}

fn ladder_value(l: &Ladder) -> Value {
    let mut pairs = Vec::new();
    if let Some(f) = &l.focus {
        pairs.push(("focus", f.as_str().into()));
    }
    if !l.examples.is_empty() {
        pairs.push((
            "examples",
            l.examples
                .iter()
                .map(|e| {
                    let mut p = vec![("text", Value::from(e.text.as_str()))];
                    if !e.show.is_empty() {
                        p.push(("show", states_value(&e.show)));
                    }
                    if !e.params.is_empty() {
                        p.push((
                            "params",
                            Value::Object(
                                e.params
                                    .iter()
                                    .map(|(k, v)| (k.clone(), param_value(v)))
                                    .collect(),
                            ),
                        ));
                    }
                    obj(p)
                })
                .collect(),
        ));
    }
    if !l.steps.is_empty() {
        pairs.push((
            "solution_steps",
            l.steps
                .iter()
                .enumerate()
                .map(|(i, s)| match l.step_show.get(i) {
                    Some(show) if !show.is_empty() => obj(vec![
                        ("text", s.as_str().into()),
                        ("show", states_value(show)),
                    ]),
                    _ => Value::from(s.as_str()),
                })
                .collect(),
        ));
    }
    if let Some(e) = &l.each {
        let mut p = vec![("of", Value::from(e.of.as_str()))];
        if !e.derive.is_empty() {
            p.push((
                "derive",
                Value::Object(
                    e.derive
                        .iter()
                        .map(|(k, f)| (k.clone(), Value::from(f.name())))
                        .collect(),
                ),
            ));
        }
        p.push(("above", e.above.as_str().into()));
        p.push(("below", e.below.as_str().into()));
        if let Some(on) = &e.on {
            p.push(("on", on.as_str().into()));
        }
        pairs.push(("each", obj(p)));
    }
    obj(pairs)
}

fn states_value(states: &[SceneState]) -> Value {
    states
        .iter()
        .map(|s| {
            s.values()
                .iter()
                .map(|&v| Value::from(v))
                .collect::<Value>()
        })
        .collect()
}

/// The schema 3 fields of a task or a family. Defaults are left out; `skill` is always
/// written.
pub(super) fn meta_pairs(meta: &Meta, pairs: &mut Vec<(&'static str, Value)>) {
    if let Some(s) = &meta.skill {
        pairs.push(("skill", s.as_str().into()));
    }
    if meta.objective != Objective::default() {
        pairs.push(("objective", meta.objective.name().into()));
    }
    if meta.interaction != Interaction::default() {
        pairs.push(("interaction", meta.interaction.name().into()));
    }
    if meta.grading != Grading::default() {
        pairs.push(("evidence", meta.grading.name().into()));
    }
    if meta.role != Role::default() {
        pairs.push(("role", meta.role.name().into()));
    }
    if !meta.open.is_empty() {
        pairs.push(("open", names(&meta.open, Capability::name)));
    }
    if let Some(c) = &meta.context {
        pairs.push(("context", c.as_str().into()));
    }
    if !meta.ladder.is_empty() {
        pairs.push(("ladder", ladder_value(&meta.ladder)));
    }
    if let Some(k) = meta.model {
        pairs.push(("model", k.name().into()));
    }
    if !meta.intro.is_empty() {
        pairs.push((
            "intro",
            meta.intro
                .iter()
                .map(|s| {
                    let mut p = vec![("text", Value::from(s.text.as_str()))];
                    if !s.show.is_empty() {
                        p.push(("show", states_value(&s.show)));
                    }
                    obj(p)
                })
                .collect(),
        ));
    }
    if let Some(o) = &meta.observe {
        pairs.push((
            "observe",
            o.values().iter().map(|&v| Value::from(v)).collect(),
        ));
    }
    if meta.optional {
        pairs.push(("optional", true.into()));
    }
}

fn oracle_value(name: &str, by: Measure, of: &str) -> Value {
    obj(vec![
        ("name", name.into()),
        ("of", by.name().into()),
        ("args", Value::from(vec![of])),
    ])
}

fn answer_spec_value(a: &AnswerSpec) -> Value {
    match a {
        AnswerSpec::Sequence {
            by,
            of,
            item,
            separator,
        } => {
            let mut pairs = vec![
                ("kind", "sequence".into()),
                ("oracle", oracle_value("order_by", *by, of)),
                ("item", item.as_str().into()),
            ];
            if let Some(s) = separator {
                pairs.push((
                    "separator",
                    obj(vec![
                        ("key", s.key.as_str().into()),
                        ("text", s.text.as_str().into()),
                        ("value", Value::from(s.value)),
                    ]),
                ));
            }
            obj(pairs)
        }
        AnswerSpec::Sign {
            by,
            of,
            options,
            negative,
            zero,
            positive,
        } => {
            let mut signs = vec![
                ("negative", Value::from(negative.as_str())),
                ("positive", positive.as_str().into()),
            ];
            if let Some(z) = zero {
                signs.push(("zero", z.as_str().into()));
            }
            obj(vec![
                ("kind", "choice".into()),
                ("oracle", oracle_value("sign_of", *by, of)),
                (
                    "options",
                    options
                        .iter()
                        .map(|o| {
                            obj(vec![
                                ("key", o.key.as_str().into()),
                                ("text", o.text.as_str().into()),
                            ])
                        })
                        .collect(),
                ),
                ("signs", obj(signs)),
            ])
        }
        AnswerSpec::Integer { of } => obj(vec![
            ("kind", "integer".into()),
            ("param", of.as_str().into()),
        ]),
        AnswerSpec::Composite { parts } => obj(vec![
            ("kind", "composite".into()),
            (
                "parts",
                parts
                    .iter()
                    .map(|p| {
                        let mut pairs = vec![
                            ("name", Value::from(p.name.as_str())),
                            ("label", p.label.as_str().into()),
                            ("answer", answer_spec_value(&p.answer)),
                        ];
                        if p.given {
                            pairs.push(("given", true.into()));
                        }
                        obj(pairs)
                    })
                    .collect(),
            ),
        ]),
    }
}

fn family_value(f: &Family) -> Value {
    let mut pairs = vec![
        ("id", Value::from(f.id.as_str())),
        ("title", f.title.as_str().into()),
        (
            "params",
            Value::Object(
                f.params
                    .iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            obj(vec![("values", v.iter().map(param_value).collect())]),
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "variant_key",
            match &f.variant_key {
                VariantKey::Params(names) => {
                    names.iter().map(|n| Value::from(n.as_str())).collect()
                }
                VariantKey::Normalized { by, of } => obj(vec![
                    ("name", by.name().into()),
                    ("args", Value::from(vec![of.as_str()])),
                ]),
            },
        ),
        ("prompt", f.prompt.as_str().into()),
        ("hint", f.hint.as_str().into()),
        ("answer", answer_spec_value(&f.answer)),
    ];
    if f.primary {
        pairs.push(("primary", true.into()));
    }
    if !f.derive.is_empty() {
        pairs.push((
            "derive",
            Value::Object(
                f.derive
                    .iter()
                    .map(|(k, d)| {
                        (
                            k.clone(),
                            obj(vec![
                                ("name", d.by.name().into()),
                                (
                                    "args",
                                    d.args.iter().map(|a| Value::from(a.as_str())).collect(),
                                ),
                            ]),
                        )
                    })
                    .collect(),
            ),
        ));
    }
    if !f.legacy_ids.is_empty() {
        pairs.push((
            "legacy_ids",
            f.legacy_ids
                .iter()
                .map(|l| Value::from(l.as_str()))
                .collect(),
        ));
    }
    meta_pairs(&f.meta, &mut pairs);
    obj(pairs)
}

fn rule_value(r: &Rule) -> Value {
    match r {
        Rule::Abs => obj(vec![("name", "abs".into())]),
        Rule::Offset { by } => obj(vec![("name", "offset".into()), ("by", Value::from(*by))]),
        Rule::Measure { of } => obj(vec![("name", "measure".into()), ("of", of.name().into())]),
    }
}

/// The top-level fields schema 3 adds.
pub(super) fn pack_pairs(p: &Pack, pairs: &mut Vec<(&'static str, Value)>) {
    pairs.push((
        "skills",
        p.skills()
            .iter()
            .map(|s| {
                let mut sp = vec![
                    ("id", Value::from(s.id.as_str())),
                    ("title", s.title.as_str().into()),
                ];
                if !s.requires.is_empty() {
                    sp.push((
                        "requires",
                        s.requires.iter().map(|r| Value::from(r.as_str())).collect(),
                    ));
                }
                obj(sp)
            })
            .collect(),
    ));
    if !p.hypotheses().is_empty() {
        pairs.push((
            "hypotheses",
            p.hypotheses()
                .iter()
                .map(|h| {
                    let mut hp = vec![
                        ("tag", Value::from(h.tag.as_str())),
                        ("skill", h.skill.as_str().into()),
                        ("contrast_prompt", h.contrast_prompt.as_str().into()),
                    ];
                    if let Some(r) = &h.rule {
                        hp.push(("rule", rule_value(r)));
                    }
                    if !h.probe.is_empty() {
                        hp.push((
                            "probe",
                            h.probe.iter().map(|t| Value::from(t.as_str())).collect(),
                        ));
                    }
                    obj(hp)
                })
                .collect(),
        ));
    }
    if !p.families().is_empty() {
        pairs.push(("families", p.families().iter().map(family_value).collect()));
    }
}

/// Whether a task counts for the orphan rule of schema 2 (every task leads to a goal):
/// only lesson tasks do. Practice, application and reserve tasks stand beside the path.
pub(super) fn on_the_path(t: &Task) -> bool {
    t.meta.role == Role::Lesson && !t.meta.optional
}

/// The parameters a typed answer reads directly.
fn answer_params<'a>(spec: &'a AnswerSpec, out: &mut Vec<&'a str>) {
    match spec {
        AnswerSpec::Integer { of } => out.push(of),
        AnswerSpec::Composite { parts } => parts.iter().for_each(|p| answer_params(&p.answer, out)),
        AnswerSpec::Sequence { .. } | AnswerSpec::Sign { .. } => {}
    }
}
