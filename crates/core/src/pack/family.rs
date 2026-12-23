//! Schema 3: what a task is for, skills, hypotheses and families of generated
//! instances.
//!
//! A family is data: enumerated parameter values, parameters derived by a named
//! function, a prompt template and an answer described by a named oracle
//! ([`super::oracle`]). The core enumerates the whole (small) space when the pack is
//! checked and turns every combination into an ordinary [`super::Task`] with a stable
//! identifier, so a session, a receipt and a review handle an instance exactly like a
//! task an author wrote by hand. Nothing in a pack is executed.

use super::oracle::{self, Derive, ItemFn, Measure, Normalize, Rule};
use super::{Pack, Task};
use crate::answer::{Answer, ChoiceOption, Expected, Part};
use crate::digest::sha256_hex;
use crate::model::TaskId;
use crate::scene::{SceneKind, SceneState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! named {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$vdoc])* $variant),+
        }

        impl $name {
            /// Every value, the default first.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The name a pack uses.
            pub fn name(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }

            /// The value with this name.
            pub fn named(name: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|v| v.name() == name)
            }
        }

        impl Default for $name {
            fn default() -> $name {
                $name::ALL[0]
            }
        }
    };
}

named! {
    /// Which action of the learner a task is about.
    Objective {
        /// Bring the knowledge back or compute: the model must not do it for the learner.
        Recall => "recall",
        /// Read or find a quantity on the model: using the model is the point.
        Measure => "measure",
    }
}

named! {
    /// How the learner works on a task.
    Interaction {
        /// Answer directly.
        Direct => "direct",
        /// Commit a prediction, then test it on the model.
        Predict => "predict",
    }
}

named! {
    /// Whether an answer is evidence of what the learner knows.
    Grading {
        /// It is graded.
        Graded => "graded",
        /// It is kept as an observation; no grade, no schedule, no level.
        Formative => "formative",
    }
}

named! {
    /// The place of a task in the learning cycle.
    Role {
        /// Part of the lesson.
        Lesson => "lesson",
        /// Extra practice.
        Practice => "practice",
        /// Applying the principle in another setting, with help available.
        Application => "application",
        /// A held-back check in a new situation. Never listed, never shown to a tutor.
        Reserve => "reserve",
    }
}

named! {
    /// A capability of a scene that a `recall` task may leave open before it is
    /// finished. The still frame is always open.
    Capability {
        /// The position of the object.
        Geometry => "geometry",
        /// Changing parameters by any means.
        Controls => "controls",
        /// Numeric readouts.
        Readout => "readout",
        /// The table of values.
        Table => "table",
        /// Animation.
        Play => "play",
    }
}

/// A value of a family parameter: a whole number or a short list of whole numbers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    /// One whole number.
    Int(i64),
    /// A list of whole numbers.
    List(Vec<i64>),
}

/// One example of a ladder: the mechanism on other data.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    /// The text.
    pub text: String,
    /// In a family: the parameter values the example works through. It is never shown
    /// for the instance with exactly these values. Empty when the example uses data no
    /// instance has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, ParamValue>,
    /// States of the model marked while the example is shown, in the order the text
    /// mentions them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub show: Vec<SceneState>,
}

/// One short step of an explanation with what the model shows beside it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// The text.
    pub text: String,
    /// States of the model marked while the step is shown. The first is where the
    /// model itself goes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub show: Vec<SceneState>,
}

/// A solution step of a family written once and rendered for every item of a list
/// parameter: which side of the separator the item is on, and why. The texts may name
/// `x` (the item's number), `item` (its text) and the derived values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Each {
    /// The list parameter.
    pub of: String,
    /// Values computed for one item, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub derive: BTreeMap<String, ItemFn>,
    /// The text for an item above the separator.
    pub above: String,
    /// The text for an item below it.
    pub below: String,
    /// The text for an item level with it. Without it such an instance is not built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
}

/// The authored levels of help besides the principle (which is the `hint`). In a
/// family the texts are templates; in a task or an instance they are final.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    /// Where to look. It leaves the decision to the learner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// Candidate examples. An instance keeps at most one: the one chosen for it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<Example>,
    /// The steps of the solution, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// What the model marks beside each step: empty, or one list per step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_show: Vec<Vec<SceneState>>,
    /// In a family: steps rendered per item, placed before `steps`. An instance has
    /// none: they are already among its steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Each>,
}

impl Ladder {
    /// Whether nothing is authored.
    pub fn is_empty(&self) -> bool {
        self == &Ladder::default()
    }
}

/// The answer of an instance by the model of one hypothesis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleAnswer {
    /// The tag of the hypothesis.
    pub tag: String,
    /// What a learner who follows the wrong rule would answer. It differs from the
    /// correct answer: rules that agree with the key on this instance are not listed.
    pub answer: Answer,
}

/// What makes a task an instance of a family.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    /// The family.
    pub family: String,
    /// The enumerated parameter values that identify the instance.
    pub params: BTreeMap<String, ParamValue>,
    /// The key of the structure of the solution. Two instances with one key are the
    /// same variant with other numbers.
    pub variant_key: String,
    /// Whether the family is the primary form of its skill.
    #[serde(default, skip_serializing_if = "is_false")]
    pub primary: bool,
    /// The key of the item of an ordering that separates its two sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// The answers by the wrong rules this instance tells apart from the key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<RuleAnswer>,
}

impl Instance {
    /// The tags of the hypotheses whose answer on this instance differs from the key.
    pub fn distinguishes(&self) -> impl Iterator<Item = &str> {
        self.rules.iter().map(|r| r.tag.as_str())
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    v == &T::default()
}

/// What a task is for (schema 3). Tasks of schemas 1 and 2 have the default: a graded
/// recall task of the lesson, answered directly, with no skill.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    /// The skill the task belongs to. Always present in schema 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// Which action is the point.
    #[serde(default, skip_serializing_if = "is_default")]
    pub objective: Objective,
    /// How the learner works on it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub interaction: Interaction,
    /// Whether the answer is graded.
    #[serde(default, skip_serializing_if = "is_default")]
    pub grading: Grading,
    /// The place in the learning cycle.
    #[serde(default, skip_serializing_if = "is_default")]
    pub role: Role,
    /// Scene capabilities open before the task is finished, sorted, none twice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<Capability>,
    /// The label of the situation of a reserve task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Authored levels of help.
    #[serde(default, skip_serializing_if = "Ladder::is_empty")]
    pub ladder: Ladder,
    /// Set when the task is an instance of a family.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<Instance>,
    /// The model the explanations of a task without a scene are shown on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<SceneKind>,
    /// Short steps shown one at a time before the prompt, each with a state of the
    /// model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intro: Vec<Step>,
    /// In a prediction: the state the learner moves the model to after committing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observe: Option<SceneState>,
    /// A lesson step offered on demand: skipping it says nothing about the learner.
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
}

impl Meta {
    /// Whether this is the meta of a task of schema 1 or 2.
    pub fn is_default(&self) -> bool {
        self == &Meta::default()
    }
}

/// A skill: what the knowledge map is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// Identifier, unique in the pack.
    pub id: String,
    /// Title.
    pub title: String,
    /// Skills that come first.
    pub requires: Vec<String>,
}

/// A hypothesis: a wrong rule a learner may follow.
#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis {
    /// Tag, unique in the pack.
    pub tag: String,
    /// The skill it is about.
    pub skill: String,
    /// The authored question that asks the learner to compare two cases.
    pub contrast_prompt: String,
    /// The model of the rule, when it can be computed.
    pub rule: Option<Rule>,
    /// Fixed tasks that tell the rule apart from the correct one, when there is no
    /// model (a person checks that they do).
    pub probe: Vec<TaskId>,
}

/// The separator item of an ordering: a fixed level the learner places among the
/// values (the zero height).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Separator {
    /// Item key.
    pub key: String,
    /// Item text.
    pub text: String,
    /// The value of the level. It is the same by every rule.
    pub value: i64,
}

/// One part of a composite answer of a family.
#[derive(Debug, Clone, PartialEq)]
pub struct PartSpec {
    /// Name, unique in the answer.
    pub name: String,
    /// Label of the input.
    pub label: String,
    /// The part follows from prerequisites without the skill under test, so it does
    /// not widen the guess space.
    pub given: bool,
    /// How the part is answered (never composite).
    pub answer: AnswerSpec,
}

/// How the answer of every instance of a family is computed.
#[derive(Debug, Clone, PartialEq)]
pub enum AnswerSpec {
    /// Put the items (one per number of the list parameter `of`, and the separator) in
    /// the order of their values by `by`.
    Sequence {
        /// The measure.
        by: Measure,
        /// The list parameter.
        of: String,
        /// The text of an item, with `{}` for its number.
        item: String,
        /// A fixed level placed among the values.
        separator: Option<Separator>,
    },
    /// Choose the option that names the sign of the value of parameter `of` by `by`.
    Sign {
        /// The measure.
        by: Measure,
        /// The whole-number parameter.
        of: String,
        /// The options.
        options: Vec<ChoiceOption>,
        /// Key of the option for a negative value.
        negative: String,
        /// Key of the option for zero, when the family has one.
        zero: Option<String>,
        /// Key of the option for a positive value.
        positive: String,
    },
    /// Type the value of the whole-number parameter `of`.
    Integer {
        /// The parameter.
        of: String,
    },
    /// Named parts, each of another kind.
    Composite {
        /// The parts, in display order.
        parts: Vec<PartSpec>,
    },
}

/// A parameter computed from enumerated ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeriveSpec {
    /// The function.
    pub by: Derive,
    /// Names of enumerated whole-number parameters.
    pub args: Vec<String>,
}

/// How the structure key of an instance is computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariantKey {
    /// The values of these parameters.
    Params(Vec<String>),
    /// A named normalization of a list parameter.
    Normalized {
        /// The normalization.
        by: Normalize,
        /// The list parameter.
        of: String,
    },
}

/// A family of instances.
#[derive(Debug, Clone, PartialEq)]
pub struct Family {
    /// Identifier, at most [`crate::limits::MAX_FAMILY_ID_LEN`] bytes.
    pub id: String,
    /// Whether this is the primary form of its skill: the one levels and the review
    /// card are counted on. A skill has at most one.
    pub primary: bool,
    /// Title of every instance.
    pub title: String,
    /// Enumerated parameters and their values. The instances are the product.
    pub params: BTreeMap<String, Vec<ParamValue>>,
    /// Derived parameters.
    pub derive: BTreeMap<String, DeriveSpec>,
    /// The structure key.
    pub variant_key: VariantKey,
    /// Prompt template.
    pub prompt: String,
    /// Template of the principle level.
    pub hint: String,
    /// The answer.
    pub answer: AnswerSpec,
    /// Skill, objective, interaction, grading, role, open capabilities and the ladder
    /// templates of every instance. `instance` is unset here.
    pub meta: Meta,
    /// Tasks of earlier revisions whose history this family shows.
    pub legacy_ids: Vec<TaskId>,
}

/// A value a template can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// A parameter value.
    Value(ParamValue),
    /// Ready text (part of an answer; solution steps only).
    Text(String),
}

fn number(n: i64) -> String {
    // The typographic minus in text; input always takes the ASCII one.
    if n < 0 {
        format!("\u{2212}{}", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

/// One piece of a parsed template.
enum Piece<'a> {
    Text(&'a str),
    /// `{name}` or `{name|pattern}`.
    Hole(&'a str, Option<&'a str>),
}

fn pieces(template: &str) -> Result<Vec<Piece<'_>>, &'static str> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find(['{', '}']) {
        if rest.as_bytes()[open] == b'}' {
            return Err("a closing brace without an opening one");
        }
        if open > 0 {
            out.push(Piece::Text(&rest[..open]));
        }
        let body = &rest[open + 1..];
        // The pattern may hold `{}`; the hole ends at the first `}` outside of it.
        let mut end = None;
        let mut i = 0;
        let bytes = body.as_bytes();
        while i < bytes.len() {
            match bytes[i] {
                b'{' if bytes.get(i + 1) == Some(&b'}') => i += 2,
                b'{' => return Err("a brace inside a placeholder"),
                b'}' => {
                    end = Some(i);
                    break;
                }
                _ => i += 1,
            }
        }
        let Some(end) = end else {
            return Err("a placeholder is not closed");
        };
        let (name, pattern) = match body[..end].split_once('|') {
            Some((n, p)) => (n, Some(p)),
            None => (&body[..end], None),
        };
        if name.is_empty() || name.contains('{') {
            return Err("a placeholder without a name");
        }
        if pattern.is_some_and(|p| !p.contains("{}")) {
            return Err("a pattern without {}");
        }
        out.push(Piece::Hole(name, pattern));
        rest = &body[end + 1..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    Ok(out)
}

/// The names a template refers to, or what is wrong with its syntax.
pub fn template_names(template: &str) -> Result<Vec<&str>, &'static str> {
    Ok(pieces(template)?
        .into_iter()
        .filter_map(|p| match p {
            Piece::Hole(name, _) => Some(name),
            Piece::Text(_) => None,
        })
        .collect())
}

/// Fills a template: `{name}` is the value (a list joined by ", "), `{name|sin {}°}`
/// applies the pattern to the value or to every number of a list. `None` when the
/// template is malformed or names something `vars` does not have (a checked pack never
/// does).
pub fn render(template: &str, vars: &BTreeMap<String, Shown>) -> Option<String> {
    let mut out = String::new();
    for piece in pieces(template).ok()? {
        match piece {
            Piece::Text(t) => out.push_str(t),
            Piece::Hole(name, pattern) => {
                let fill = |s: String| match pattern {
                    Some(p) => p.replace("{}", &s),
                    None => s,
                };
                match vars.get(name)? {
                    Shown::Text(t) => out.push_str(&fill(t.clone())),
                    Shown::Value(ParamValue::Int(n)) => out.push_str(&fill(number(*n))),
                    Shown::Value(ParamValue::List(l)) => {
                        let parts: Vec<String> = l.iter().map(|n| fill(number(*n))).collect();
                        out.push_str(&parts.join(", "));
                    }
                }
            }
        }
    }
    Some(out)
}

/// Why an instance of a family cannot be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceError {
    /// The answer or a derived value is not defined for these parameter values (a tie
    /// in an order, a sign the options do not have, a function outside its domain).
    Undefined {
        /// The parameter values, as JSON.
        params: String,
        /// What is not defined.
        detail: &'static str,
    },
    /// An instance of the primary form agrees with the answer by a wrong rule, so a
    /// learner who follows that rule would pass it.
    NotDistinguishing {
        /// The parameter values, as JSON.
        params: String,
        /// The hypothesis.
        tag: String,
    },
}

/// The value of a whole-number parameter.
fn int(vars: &BTreeMap<String, ParamValue>, name: &str) -> Option<i64> {
    match vars.get(name)? {
        ParamValue::Int(n) => Some(*n),
        ParamValue::List(_) => None,
    }
}

fn list<'a>(vars: &'a BTreeMap<String, ParamValue>, name: &str) -> Option<&'a [i64]> {
    match vars.get(name)? {
        ParamValue::List(l) => Some(l),
        ParamValue::Int(_) => None,
    }
}

/// The contract of one instance: the correct one (`rule` is `None`) or the one a
/// learner who follows `rule` would satisfy. `None` where it is not defined.
fn contract(
    spec: &AnswerSpec,
    vars: &BTreeMap<String, ParamValue>,
    rule: Option<Rule>,
) -> Option<Expected> {
    match spec {
        AnswerSpec::Sequence {
            by,
            of,
            item,
            separator,
        } => {
            let xs = list(vars, of)?;
            let mut values: Vec<f64> = xs.iter().map(|&x| oracle::value(*by, rule, x)).collect();
            let mut items: Vec<ChoiceOption> = xs
                .iter()
                .map(|&x| ChoiceOption {
                    key: format!("v{x}"),
                    text: item.replace("{}", &number(x)),
                })
                .collect();
            if let Some(s) = separator {
                // The level is where it is by every rule.
                values.push(s.value as f64);
                items.push(ChoiceOption {
                    key: s.key.clone(),
                    text: s.text.clone(),
                });
            }
            let order = oracle::order(&values)?
                .into_iter()
                .map(|i| items[i].key.clone())
                .collect();
            Some(Expected::Sequence { items, order })
        }
        AnswerSpec::Sign {
            by,
            of,
            options,
            negative,
            zero,
            positive,
        } => {
            let correct = match oracle::sign(oracle::value(*by, rule, int(vars, of)?))? {
                -1 => negative.clone(),
                0 => zero.clone()?,
                _ => positive.clone(),
            };
            Some(Expected::KeyedChoice {
                options: options.clone(),
                correct,
            })
        }
        AnswerSpec::Integer { of } => Some(Expected::Integer {
            value: int(vars, of)?,
        }),
        AnswerSpec::Composite { parts } => Some(Expected::Composite {
            parts: parts
                .iter()
                .map(|p| {
                    Some(Part {
                        name: p.name.clone(),
                        label: p.label.clone(),
                        given: p.given,
                        answer: contract(&p.answer, vars, rule)?,
                    })
                })
                .collect::<Option<Vec<Part>>>()?,
        }),
    }
}

/// The answer as text, for a solution step.
fn answer_text(e: &Expected) -> String {
    let text_of = |options: &[ChoiceOption], key: &String| {
        options
            .iter()
            .find(|o| &o.key == key)
            .map(|o| o.text.clone())
            .unwrap_or_default()
    };
    match e {
        Expected::Sequence { items, order } => order
            .iter()
            .map(|k| text_of(items, k))
            .collect::<Vec<_>>()
            .join(", "),
        Expected::KeyedChoice { options, correct } => text_of(options, correct),
        Expected::Integer { value } => number(*value),
        Expected::Composite { parts } => parts
            .iter()
            .map(|p| answer_text(&p.answer))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// The identifier of the instance of `family` with these enumerated parameter values:
/// `<family>.<12 hex digits>` of the SHA-256 of the family identifier and the values.
/// The definition of the family is not part of it, so correcting a prompt does not
/// rename the instances a learner has already seen.
pub fn instance_id(family: &str, params: &BTreeMap<String, ParamValue>) -> String {
    // A map of whole numbers and lists of them always serializes.
    let values = serde_json::to_string(params).unwrap_or_default();
    let digest = sha256_hex(format!("{family}\n{values}").as_bytes());
    format!("{family}.{}", &digest[..12])
}

impl Family {
    /// Every instance: one task per combination of the enumerated parameter values, in
    /// the order of the parameter names and of the values as written. `hypotheses` are
    /// those of the pack; the ones of this family's skill that have a model are
    /// answered on every instance.
    pub fn instances(&self, hypotheses: &[Hypothesis]) -> Result<Vec<Task>, InstanceError> {
        let rules: Vec<(&str, Rule)> = hypotheses
            .iter()
            .filter(|h| Some(&h.skill) == self.meta.skill.as_ref())
            .filter_map(|h| Some((h.tag.as_str(), h.rule?)))
            .collect();
        let names: Vec<&String> = self.params.keys().collect();
        let mut at = vec![0usize; names.len()];
        let mut out = Vec::new();
        loop {
            let params: BTreeMap<String, ParamValue> = names
                .iter()
                .zip(&at)
                .map(|(n, &i)| ((*n).clone(), self.params[*n][i].clone()))
                .collect();
            out.push(self.instance(params, &rules)?);
            // The next combination: the last parameter turns fastest.
            let mut k = names.len();
            loop {
                if k == 0 {
                    return Ok(out);
                }
                k -= 1;
                at[k] += 1;
                if at[k] < self.params[names[k]].len() {
                    break;
                }
                at[k] = 0;
            }
        }
    }

    fn instance(
        &self,
        params: BTreeMap<String, ParamValue>,
        rules: &[(&str, Rule)],
    ) -> Result<Task, InstanceError> {
        let shown = serde_json::to_string(&params).unwrap_or_default();
        let undefined = |detail| InstanceError::Undefined {
            params: shown.clone(),
            detail,
        };
        let mut vars = params.clone();
        for (name, d) in &self.derive {
            let args: Option<Vec<i64>> = d.args.iter().map(|a| int(&params, a)).collect();
            let value = args
                .and_then(|a| d.by.apply(&a))
                .ok_or_else(|| undefined("a derived parameter is not defined"))?;
            vars.insert(name.clone(), ParamValue::Int(value));
        }
        let variant_key = match &self.variant_key {
            VariantKey::Params(names) => names
                .iter()
                .map(|n| {
                    let v = vars
                        .get(n)
                        .map(|v| serde_json::to_string(v).unwrap_or_default());
                    format!("{n}={}", v.unwrap_or_default())
                })
                .collect::<Vec<_>>()
                .join(";"),
            VariantKey::Normalized { by, of } => list(&vars, of)
                .and_then(|l| by.key(l))
                .ok_or_else(|| undefined("the structure key is not defined"))?,
        };
        let answer = contract(&self.answer, &vars, None)
            .filter(|e| e.validate().is_ok())
            .ok_or_else(|| undefined("the answer is not defined or not unique"))?;
        let key = answer.solution();
        let mut rule_answers = Vec::new();
        for (tag, rule) in rules {
            // A rule that has no defined answer here tells nothing apart.
            let by_rule = contract(&self.answer, &vars, Some(*rule))
                .filter(|e| e.validate().is_ok())
                .map(|e| e.solution())
                .filter(|a| !answer.same_answer(a, &key));
            match by_rule {
                Some(a) => rule_answers.push(RuleAnswer {
                    tag: (*tag).to_owned(),
                    answer: a,
                }),
                None if self.primary => {
                    return Err(InstanceError::NotDistinguishing {
                        params: shown.clone(),
                        tag: (*tag).to_owned(),
                    });
                }
                None => {}
            }
        }

        let id = instance_id(&self.id, &params);
        let mut text_vars: BTreeMap<String, Shown> = vars
            .iter()
            .map(|(k, v)| (k.clone(), Shown::Value(v.clone())))
            .collect();
        let text = |t: &str, vars: &BTreeMap<String, Shown>| {
            render(t, vars).ok_or_else(|| undefined("a template names an unknown value"))
        };
        let prompt = text(&self.prompt, &text_vars)?;
        let hint = text(&self.hint, &text_vars)?;
        let focus = match &self.meta.ladder.focus {
            Some(f) => Some(text(f, &text_vars)?),
            None => None,
        };
        // The example is one that works through other data than this instance, picked
        // by the identifier alone: the choice says nothing about the answer.
        let candidates: Vec<&Example> = self
            .meta
            .ladder
            .examples
            .iter()
            .filter(|e| e.params.is_empty() || e.params != params)
            .collect();
        let examples = if candidates.is_empty() {
            Vec::new()
        } else {
            let pick = u64::from_str_radix(&sha256_hex(id.as_bytes())[..12], 16).unwrap_or(0);
            let chosen = candidates[(pick % candidates.len() as u64) as usize];
            vec![Example {
                text: chosen.text.clone(),
                params: BTreeMap::new(),
                show: chosen.show.clone(),
            }]
        };
        // Only the steps of the solution may show the answer.
        text_vars.insert("answer".to_owned(), Shown::Text(answer_text(&answer)));
        let separator = match &self.answer {
            AnswerSpec::Sequence {
                separator: Some(s), ..
            } => Some(s.key.clone()),
            _ => None,
        };
        if let (Some(sep), Expected::Sequence { items, order }) = (&separator, &answer) {
            let at = order.iter().position(|k| k == sep).unwrap_or(0);
            let side = |keys: &[String]| {
                let texts: Vec<String> = keys
                    .iter()
                    .filter_map(|k| items.iter().find(|i| &i.key == k))
                    .map(|i| i.text.clone())
                    .collect();
                if texts.is_empty() {
                    "none".to_owned()
                } else {
                    texts.join(", ")
                }
            };
            text_vars.insert("below".to_owned(), Shown::Text(side(&order[..at])));
            text_vars.insert("above".to_owned(), Shown::Text(side(&order[at + 1..])));
        }
        // Steps written once per item come first: each says which side the item is on
        // and marks its state on the model.
        let mut steps = Vec::new();
        let mut step_show = Vec::new();
        if let (
            Some(each),
            AnswerSpec::Sequence {
                by,
                item,
                separator,
                ..
            },
        ) = (&self.meta.ladder.each, &self.answer)
        {
            let level = separator.as_ref().map_or(0.0, |s| s.value as f64);
            let xs = list(&vars, &each.of)
                .ok_or_else(|| undefined("the per-item steps name no list parameter"))?;
            for &x in xs {
                let value = oracle::value(*by, None, x);
                let template = if value > level {
                    &each.above
                } else if value < level {
                    &each.below
                } else {
                    each.on
                        .as_ref()
                        .ok_or_else(|| undefined("an item is level with the separator"))?
                };
                let mut item_vars = text_vars.clone();
                item_vars.insert("x".to_owned(), Shown::Value(ParamValue::Int(x)));
                item_vars.insert(
                    "item".to_owned(),
                    Shown::Text(item.replace("{}", &number(x))),
                );
                for (name, f) in &each.derive {
                    item_vars.insert(name.clone(), Shown::Value(ParamValue::Int(f.apply(x))));
                }
                steps.push(text(template, &item_vars)?);
                step_show.push(match self.meta.model {
                    Some(kind) => i32::try_from(x)
                        .ok()
                        .and_then(|x| SceneState::new(kind, &[x]).ok())
                        .map(|s| vec![s])
                        .ok_or_else(|| undefined("an item is not a state of the model"))?,
                    None => Vec::new(),
                });
            }
        }
        let own = self.meta.ladder.steps.len();
        for (i, s) in self.meta.ladder.steps.iter().enumerate() {
            steps.push(text(s, &text_vars)?);
            step_show.push(
                self.meta
                    .ladder
                    .step_show
                    .get(i)
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        debug_assert!(steps.len() >= own);
        if steps.len() > crate::pedagogy::ladder::MAX_SOLUTION_STEPS {
            return Err(undefined("the solution has too many steps"));
        }
        if step_show.iter().all(Vec::is_empty) {
            step_show.clear();
        }

        let task = Task {
            id: TaskId::new(id).map_err(|_| undefined("the identifier is not valid"))?,
            requires: Vec::new(),
            title: self.title.clone(),
            prompt,
            hint,
            scene: None,
            answer,
            misconceptions: Vec::new(),
            sources: Vec::new(),
            meta: Meta {
                ladder: Ladder {
                    focus,
                    examples,
                    steps,
                    step_show,
                    each: None,
                },
                instance: Some(Instance {
                    family: self.id.clone(),
                    params,
                    variant_key,
                    primary: self.primary,
                    separator,
                    rules: rule_answers,
                }),
                ..self.meta.clone()
            },
        };
        task.check_invariants()
            .map_err(|_| undefined("the instance is not a valid task"))?;
        // A rendered level is shown by a session, which bounds its length.
        let l = &task.meta.ladder;
        let too_long = [&task.prompt, &task.hint]
            .into_iter()
            .chain(l.focus.iter())
            .chain(l.examples.iter().map(|e| &e.text))
            .chain(l.steps.iter())
            .any(|t| t.chars().count() > super::MAX_TEXT_CHARS);
        if too_long {
            return Err(undefined("a rendered text is too long"));
        }
        Ok(task)
    }
}

/// How an answer to an ordering with a separator splits into two independent
/// judgements (EVD-15). The core derives them; no model is involved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Components {
    /// Every item is on the correct side of the separator (for the signed height: the
    /// learner put each height on the right side of zero).
    pub sides: bool,
    /// The items that belong to each side are in the correct order among themselves.
    pub order: bool,
}

impl Task {
    /// The instance data, when the task is an instance of a family.
    pub fn instance(&self) -> Option<&Instance> {
        self.meta.instance.as_ref()
    }

    /// The two components of an answer to an ordering with a separator. `None` for
    /// any other task, or an answer the contract cannot grade.
    pub fn components(&self, answer: &Answer) -> Option<Components> {
        let sep = self.instance()?.separator.as_ref()?;
        let (Expected::Sequence { order, .. }, Answer::Sequence { keys }) = (&self.answer, answer)
        else {
            return None;
        };
        self.answer.check(answer).ok()?;
        let split = |keys: &'_ [String]| -> Option<(Vec<String>, Vec<String>)> {
            let at = keys.iter().position(|k| k == sep)?;
            Some((keys[..at].to_vec(), keys[at + 1..].to_vec()))
        };
        let (key_low, key_high) = split(order)?;
        let (low, high) = split(keys)?;
        let same_set =
            |a: &[String], b: &[String]| a.len() == b.len() && a.iter().all(|k| b.contains(k));
        // The order of the items that truly belong to one side, as the learner put them.
        let kept = |side: &[String]| -> Vec<&String> {
            keys.iter().filter(|k| side.contains(k)).collect()
        };
        Some(Components {
            sides: same_set(&low, &key_low) && same_set(&high, &key_high),
            order: kept(&key_low).into_iter().eq(key_low.iter())
                && kept(&key_high).into_iter().eq(key_high.iter()),
        })
    }

    /// The tags of the hypotheses whose model gives exactly this (wrong) answer on this
    /// instance. Each is a possible explanation, never an established cause; with two
    /// tags neither is singled out.
    pub fn rule_tags(&self, answer: &Answer) -> Vec<&str> {
        self.instance()
            .map(|i| {
                i.rules
                    .iter()
                    .filter(|r| self.answer.same_answer(&r.answer, answer))
                    .map(|r| r.tag.as_str())
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// What an instance is picked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The lesson or practice: any instance will do, and structures the learner has
    /// not seen are spent sparingly.
    Lesson,
    /// A delayed check of a new variant: only a structure the learner has not seen.
    Delayed,
}

/// What the learner was already shown of a family.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    /// Instances that were disclosed (answered or not).
    pub instances: &'a BTreeSet<TaskId>,
    /// Structure keys of the disclosed instances.
    pub keys: &'a BTreeSet<String>,
}

impl Pack {
    /// The next instance of `family` for `purpose`. Deterministic: instances are taken
    /// in the order of their identifiers.
    ///
    /// The last `held` structure keys the learner has not seen are kept for delayed
    /// checks: the lesson takes a new structure only while more than `held` are left,
    /// then familiar structures with other numbers, and the held ones last. A delayed
    /// check gets an unseen structure or `None`: a familiar structure is never offered
    /// as a new variant.
    pub fn pick_instance<'a>(
        &'a self,
        family: &'a str,
        seen: Seen<'_>,
        purpose: Purpose,
        held: usize,
    ) -> Option<&'a Task> {
        fn key(t: &Task) -> &str {
            t.instance().map(|i| i.variant_key.as_str()).unwrap_or("")
        }
        let all: Vec<&Task> = self.instances_of(family).collect();
        // Unseen keys in the order of their first instance.
        let mut unseen: Vec<&str> = Vec::new();
        for t in &all {
            let k = key(t);
            if !seen.keys.contains(k) && !unseen.contains(&k) {
                unseen.push(k);
            }
        }
        let fresh = |t: &&&Task| !seen.instances.contains(&t.id);
        match purpose {
            Purpose::Delayed => all
                .iter()
                .filter(fresh)
                .find(|t| unseen.contains(&key(t)))
                .copied(),
            Purpose::Lesson => {
                let free = &unseen[..unseen.len().saturating_sub(held)];
                all.iter()
                    .filter(fresh)
                    .find(|t| free.contains(&key(t)))
                    .or_else(|| {
                        all.iter()
                            .filter(fresh)
                            .find(|t| seen.keys.contains(key(t)))
                    })
                    .or_else(|| all.iter().find(fresh))
                    .copied()
            }
        }
    }

    /// The first instance of a family of `skill` the learner has not seen on which the
    /// answer by hypothesis `tag` differs from the correct one: the case that tells
    /// the wrong rule apart. Chosen offline, in the order of families and identifiers.
    pub fn distinguishing(&self, skill: &str, tag: &str, seen: &BTreeSet<TaskId>) -> Option<&Task> {
        self.instances().iter().find(|t| {
            t.meta.skill.as_deref() == Some(skill)
                && !seen.contains(&t.id)
                && t.instance()
                    .is_some_and(|i| i.distinguishes().any(|d| d == tag))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> BTreeMap<String, Shown> {
        BTreeMap::from([
            ("angle".to_owned(), Shown::Value(ParamValue::Int(220))),
            ("low".to_owned(), Shown::Value(ParamValue::Int(-5))),
            (
                "angles".to_owned(),
                Shown::Value(ParamValue::List(vec![65, 155])),
            ),
            ("answer".to_owned(), Shown::Text("sin 155°".to_owned())),
        ])
    }

    #[test]
    fn a_template_shows_values_lists_and_patterns() {
        let v = vars();
        assert_eq!(
            render("Write sin {angle}° as {low}.", &v).as_deref(),
            Some("Write sin 220° as \u{2212}5.")
        );
        assert_eq!(
            render("Order {angles|sin {}°} and {angles}; {answer}", &v).as_deref(),
            Some("Order sin 65°, sin 155° and 65, 155; sin 155°")
        );
        assert_eq!(render("{missing}", &v), None);
    }

    #[test]
    fn a_malformed_template_is_refused() {
        for bad in ["{", "}", "{}", "{a|b}", "{a{b}}", "x {angle", "{|{}}"] {
            assert!(template_names(bad).is_err(), "{bad}");
        }
        assert_eq!(template_names("a {x} b {y|<{}>}").unwrap(), vec!["x", "y"]);
    }
}
