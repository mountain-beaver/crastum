//! Schema 2: validation of the JSON tree (every issue with its code and JSON Pointer),
//! construction of the typed [`Pack`] and its canonical JSON.
//!
//! The walker never trusts a type: each value is checked where it is read, every array is
//! bounded before it is iterated, unknown fields are reported, and the number of issues
//! is capped at [`bounds::MAX_ISSUES`]. Nothing is evaluated except expressions in the
//! safe grammar of [`crate::expr`].

use super::bounds::*;
use super::{
    Cell, CheckOptions, Excerpt, IssueKind, Location, MAX_TEXT_CHARS, MAX_TITLE_CHARS,
    Misconception, Pack, PackError, PackIssue, Range, SCHEMA_V3, Scene, Source, SourceRef, Table,
    Task, check_text, family::Meta, graph, is_guessable, truncate, v3, valid_locale, variants,
};
use crate::answer::{
    Answer, ChoiceOption, DEFAULT_SAMPLES, EXPR_SEED, Expected, MAX_OPTIONS, MAX_SAFE_INTEGER,
    MAX_SAMPLES, MAX_TEXT_ANSWER_CHARS, MAX_TEXT_FORMS, MIN_OPTIONS, MIN_SAMPLES, TextFault,
    TextField, VarDomain, contract_faults, json_integer, valid_unit,
};
use crate::expr::{self, Expr, MAX_EXPR_CHARS, MAX_VARS};
use crate::limits::MAX_TASKS;
use crate::model::{PackId, Revision, TaskId, check_id};
use crate::scene::solid::{self, Camera, Fallback, SolidKind, SolidParams};
use crate::scene::{SceneKind, SceneState};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Where a value sits: task index, top-level field and JSON Pointer.
#[derive(Debug, Clone)]
pub(super) struct Loc {
    task: Option<usize>,
    field: &'static str,
    path: String,
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

impl Loc {
    pub(super) fn root() -> Loc {
        Loc {
            task: None,
            field: "",
            path: String::new(),
        }
    }

    pub(super) fn task(i: usize) -> Loc {
        Loc {
            task: Some(i),
            field: "",
            path: format!("/tasks/{i}"),
        }
    }

    /// A named child. At the top level of the pack or a task it also becomes the field.
    pub(super) fn child(&self, name: &'static str) -> Loc {
        Loc {
            task: self.task,
            field: if self.field.is_empty() {
                name
            } else {
                self.field
            },
            path: format!("{}/{}", self.path, name),
        }
    }

    /// A child with a name taken from the input (unknown fields, variables). The path
    /// keeps the whole name so it resolves; only messages truncate (review 01b).
    pub(super) fn key(&self, name: &str) -> Loc {
        Loc {
            task: self.task,
            field: self.field,
            path: format!("{}/{}", self.path, escape(name)),
        }
    }

    pub(super) fn idx(&self, i: usize) -> Loc {
        Loc {
            task: self.task,
            field: self.field,
            path: format!("{}/{}", self.path, i),
        }
    }
}

#[derive(Default)]
pub(super) struct Checker {
    pub(super) issues: Vec<PackIssue>,
    cut: bool,
}

/// Parts of a task needed by the pack-level checks even when the task is invalid.
pub(super) struct TaskParts {
    pub(super) id: Option<String>,
    pub(super) requires: Vec<String>,
    pub(super) task: Option<Task>,
}

impl Checker {
    pub(super) fn push(&mut self, at: &Loc, kind: IssueKind) {
        if self.issues.len() >= MAX_ISSUES {
            if !self.cut {
                self.cut = true;
                self.issues.push(PackIssue {
                    task: None,
                    field: "",
                    path: String::new(),
                    kind: IssueKind::TooManyIssues { max: MAX_ISSUES },
                });
            }
            return;
        }
        self.issues.push(PackIssue {
            task: at.task,
            field: at.field,
            path: at.path.clone(),
            kind,
        });
    }

    pub(super) fn count(&self) -> usize {
        self.issues.len()
    }

    pub(super) fn object<'a>(&mut self, v: &'a Value, at: &Loc) -> Option<&'a Map<String, Value>> {
        let m = v.as_object();
        if m.is_none() {
            self.push(at, IssueKind::WrongType { expected: "object" });
        }
        m
    }

    /// Reports unknown fields and missing required ones.
    pub(super) fn fields(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
        required: &[&'static str],
        optional: &[&'static str],
    ) {
        for k in m.keys() {
            if !required.contains(&k.as_str()) && !optional.contains(&k.as_str()) {
                self.push(&at.key(k), IssueKind::UnknownField { field: truncate(k) });
            }
        }
        for &r in required {
            if !m.contains_key(r) {
                self.push(
                    &at.child(r),
                    IssueKind::MissingField {
                        field: r.to_owned(),
                    },
                );
            }
        }
    }

    pub(super) fn string<'a>(&mut self, v: &'a Value, at: &Loc) -> Option<&'a str> {
        let s = v.as_str();
        if s.is_none() {
            self.push(at, IssueKind::WrongType { expected: "string" });
        }
        s
    }

    pub(super) fn text(&mut self, v: &Value, at: &Loc, max: usize) -> Option<String> {
        let s = self.string(v, at)?;
        let mut found = Vec::new();
        check_text(&mut found, at.task, at.field, &at.path, s, max);
        let ok = found.is_empty();
        for i in found {
            self.push(at, i.kind);
        }
        ok.then(|| s.to_owned())
    }

    pub(super) fn id(&mut self, v: &Value, at: &Loc) -> Option<String> {
        let s = self.string(v, at)?;
        match check_id(s) {
            Ok(()) => Some(s.to_owned()),
            Err(e) => {
                self.push(at, IssueKind::InvalidId(e));
                None
            }
        }
    }

    /// An array of `min..=max` entries. Too many entries are reported and only the first
    /// `max` are returned for further checks.
    pub(super) fn array<'a>(
        &mut self,
        v: &'a Value,
        at: &Loc,
        min: usize,
        max: usize,
    ) -> Option<&'a [Value]> {
        let Some(a) = v.as_array() else {
            self.push(at, IssueKind::WrongType { expected: "array" });
            return None;
        };
        if a.len() < min {
            self.push(
                at,
                IssueKind::TooFewItems {
                    min,
                    count: a.len(),
                },
            );
        }
        if a.len() > max {
            self.push(
                at,
                IssueKind::TooManyItems {
                    max,
                    count: a.len(),
                },
            );
        }
        Some(&a[..a.len().min(max)])
    }

    pub(super) fn number(&mut self, v: &Value, at: &Loc, min: f64, max: f64) -> Option<f64> {
        let Some(x) = v.as_f64() else {
            self.push(at, IssueKind::WrongType { expected: "number" });
            return None;
        };
        if !(min..=max).contains(&x) {
            self.push(at, IssueKind::NumberOutOfRange { value: x, min, max });
            return None;
        }
        Some(x)
    }

    pub(super) fn integer(&mut self, v: &Value, at: &Loc, min: i64, max: i64) -> Option<i64> {
        let Some(x) = v.as_f64() else {
            self.push(
                at,
                IssueKind::WrongType {
                    expected: "integer",
                },
            );
            return None;
        };
        let Some(i) = json_integer(v) else {
            if x.fract() != 0.0 {
                self.push(at, IssueKind::NotAnInteger { value: x });
            } else {
                self.push(
                    at,
                    IssueKind::NumberOutOfRange {
                        value: x,
                        min: min as f64,
                        max: max as f64,
                    },
                );
            }
            return None;
        };
        if !(min..=max).contains(&i) {
            self.push(
                at,
                IssueKind::NumberOutOfRange {
                    value: x,
                    min: min as f64,
                    max: max as f64,
                },
            );
            return None;
        }
        Some(i)
    }

    pub(super) fn boolean(&mut self, v: &Value, at: &Loc) -> Option<bool> {
        let b = v.as_bool();
        if b.is_none() {
            self.push(
                at,
                IssueKind::WrongType {
                    expected: "boolean",
                },
            );
        }
        b
    }

    /// `[min, max]` with both inside `±bound` and `min < max`.
    fn range(&mut self, v: &Value, at: &Loc, bound: f64) -> Option<Range> {
        let a = self.array(v, at, 2, 2)?;
        if a.len() != 2 {
            return None;
        }
        let min = self.number(&a[0], &at.idx(0), -bound, bound);
        let max = self.number(&a[1], &at.idx(1), -bound, bound);
        let (min, max) = (min?, max?);
        if min >= max {
            self.push(at, IssueKind::RangeInvalid { min, max });
            return None;
        }
        Some(Range { min, max })
    }

    // ---------------------------------------------------------------- sources

    fn location(&mut self, v: &Value, at: &Loc) -> Option<Location> {
        let Some(m) = v.as_object().filter(|m| m.len() == 1) else {
            self.push(at, IssueKind::InvalidLocation);
            return None;
        };
        let (kind, value) = m.iter().next()?;
        let pair = |a: &[Value]| -> Option<(u32, u32)> {
            let num = |v: &Value| {
                json_integer(v)
                    .filter(|i| (1..=MAX_LOCATION).contains(i))
                    .map(|i| i as u32)
            };
            match a {
                [x, y] => num(x).zip(num(y)).filter(|(x, y)| x <= y),
                _ => None,
            }
        };
        let loc = match (kind.as_str(), value) {
            ("pages", Value::Array(a)) => pair(a).map(|(x, y)| Location::Pages(x, y)),
            ("lines", Value::Array(a)) => pair(a).map(|(x, y)| Location::Lines(x, y)),
            ("section", Value::String(_)) => {
                return self
                    .text(value, &at.key("section"), MAX_TITLE_CHARS)
                    .map(Location::Section);
            }
            _ => None,
        };
        if loc.is_none() {
            self.push(at, IssueKind::InvalidLocation);
        }
        loc
    }

    fn sources(&mut self, v: &Value, at: &Loc) -> Option<Vec<Source>> {
        let before = self.count();
        let list = self.array(v, at, 0, MAX_SOURCES)?;
        let mut out = Vec::new();
        let mut source_ids: Vec<String> = Vec::new();
        let mut excerpt_ids: Vec<String> = Vec::new();
        for (i, s) in list.iter().enumerate() {
            let at = at.idx(i);
            let Some(m) = self.object(s, &at) else {
                continue;
            };
            self.fields(m, &at, &["id", "title", "excerpts"], &[]);
            let id = m.get("id").and_then(|v| self.id(v, &at.child("id")));
            if let Some(id) = &id {
                if source_ids.contains(id) {
                    self.push(
                        &at.child("id"),
                        IssueKind::DuplicateSource { id: id.clone() },
                    );
                }
                source_ids.push(id.clone());
            }
            let title = m
                .get("title")
                .and_then(|v| self.text(v, &at.child("title"), MAX_TITLE_CHARS));
            let mut excerpts = Vec::new();
            if let Some(list) = m
                .get("excerpts")
                .and_then(|v| self.array(v, &at.child("excerpts"), 1, MAX_EXCERPTS))
            {
                for (j, e) in list.iter().enumerate() {
                    let at = at.child("excerpts").idx(j);
                    let Some(em) = self.object(e, &at) else {
                        continue;
                    };
                    self.fields(em, &at, &["id", "text", "location"], &[]);
                    let eid = em.get("id").and_then(|v| self.id(v, &at.child("id")));
                    if let Some(eid) = &eid {
                        if excerpt_ids.contains(eid) {
                            self.push(
                                &at.child("id"),
                                IssueKind::DuplicateExcerpt { id: eid.clone() },
                            );
                        }
                        excerpt_ids.push(eid.clone());
                    }
                    let text = em
                        .get("text")
                        .and_then(|v| self.text(v, &at.child("text"), MAX_TEXT_CHARS));
                    let location = em
                        .get("location")
                        .and_then(|v| self.location(v, &at.child("location")));
                    if let (Some(id), Some(text), Some(location)) = (eid, text, location) {
                        excerpts.push(Excerpt { id, text, location });
                    }
                }
            }
            if let (Some(id), Some(title)) = (id, title) {
                out.push(Source {
                    id,
                    title,
                    excerpts,
                });
            }
        }
        (self.count() == before).then_some(out)
    }

    fn refs(
        &mut self,
        v: &Value,
        at: &Loc,
        excerpts: &[(&str, &Location)],
    ) -> Option<Vec<SourceRef>> {
        let before = self.count();
        let list = self.array(v, at, 0, MAX_TASK_SOURCES)?;
        let mut out = Vec::new();
        for (i, r) in list.iter().enumerate() {
            let at = at.idx(i);
            let Some(m) = self.object(r, &at) else {
                continue;
            };
            self.fields(m, &at, &["excerpt"], &["location"]);
            let Some(id) = m
                .get("excerpt")
                .and_then(|v| self.string(v, &at.child("excerpt")))
            else {
                continue;
            };
            let Some((_, outer)) = excerpts.iter().find(|(e, _)| *e == id) else {
                self.push(
                    &at.child("excerpt"),
                    IssueKind::UnknownExcerpt { id: truncate(id) },
                );
                continue;
            };
            let location = match m.get("location") {
                None => None,
                Some(l) => match self.location(l, &at.child("location")) {
                    Some(l) if outer.contains(&l) => Some(l),
                    Some(_) => {
                        self.push(&at.child("location"), IssueKind::LocationOutsideExcerpt);
                        continue;
                    }
                    None => continue,
                },
            };
            out.push(SourceRef {
                excerpt: id.to_owned(),
                location,
            });
        }
        (self.count() == before).then_some(out)
    }

    // ---------------------------------------------------------------- scenes

    fn table(&mut self, v: &Value, at: &Loc, numeric_pair: bool) -> Option<Table> {
        let before = self.count();
        let m = self.object(v, at)?;
        self.fields(m, at, &["caption", "columns", "rows"], &[]);
        let caption = m
            .get("caption")
            .and_then(|v| self.text(v, &at.child("caption"), MAX_TITLE_CHARS));
        let mut columns = Vec::new();
        if let Some(list) = m
            .get("columns")
            .and_then(|v| self.array(v, &at.child("columns"), 1, MAX_TABLE_COLUMNS))
        {
            for (i, c) in list.iter().enumerate() {
                if let Some(c) = self.text(c, &at.child("columns").idx(i), MAX_TITLE_CHARS) {
                    columns.push(c);
                }
            }
            if numeric_pair && list.len() != 2 {
                self.push(
                    &at.child("columns"),
                    IssueKind::TableShape {
                        expected: 2,
                        found: list.len(),
                    },
                );
            }
        }
        let width = m.get("columns").and_then(Value::as_array).map(Vec::len);
        let mut rows = Vec::new();
        if let Some(list) = m
            .get("rows")
            .and_then(|v| self.array(v, &at.child("rows"), 1, MAX_TABLE_ROWS))
        {
            for (r, row) in list.iter().enumerate() {
                let at = at.child("rows").idx(r);
                let Some(cells) = self.array(row, &at, 1, MAX_TABLE_COLUMNS) else {
                    continue;
                };
                if let Some(w) = width
                    && w != cells.len()
                {
                    self.push(
                        &at,
                        IssueKind::TableShape {
                            expected: w,
                            found: cells.len(),
                        },
                    );
                }
                let mut out = Vec::new();
                for (c, cell) in cells.iter().enumerate() {
                    let at = at.idx(c);
                    match cell {
                        Value::Number(_) => {
                            if let Some(x) = self.number(cell, &at, -MAX_MAGNITUDE, MAX_MAGNITUDE) {
                                out.push(Cell::Number(x));
                            }
                        }
                        Value::String(_) if !numeric_pair => {
                            if let Some(s) = self.text(cell, &at, MAX_CELL_CHARS) {
                                out.push(Cell::Text(s));
                            }
                        }
                        _ => self.push(
                            &at,
                            IssueKind::WrongType {
                                expected: if numeric_pair {
                                    "number"
                                } else {
                                    "number or string"
                                },
                            },
                        ),
                    }
                }
                rows.push(out);
            }
        }
        if self.count() != before {
            return None;
        }
        Some(Table {
            caption: caption?,
            columns,
            rows,
        })
    }

    /// Recomputes each `(input, output)` row with `f`; `x` bounds the inputs.
    fn check_rows(
        &mut self,
        table: &Table,
        at: &Loc,
        x: Option<Range>,
        f: impl Fn(f64) -> Option<f64>,
    ) {
        for (r, row) in table.rows.iter().enumerate() {
            let [Cell::Number(input), Cell::Number(found)] = row[..] else {
                continue;
            };
            let at = at.child("rows").idx(r);
            let computed = x
                .is_none_or(|x| (x.min..=x.max).contains(&input))
                .then(|| f(input))
                .flatten()
                .filter(|v| v.is_finite());
            match computed {
                None => self.push(&at.idx(0), IssueKind::TableInputInvalid { row: r }),
                Some(c) if !expr::close(c, found, TABLE_ABS_TOLERANCE, TABLE_REL_TOLERANCE) => {
                    self.push(
                        &at.idx(1),
                        IssueKind::TableMismatch {
                            row: r,
                            input,
                            found,
                            computed: c,
                        },
                    );
                }
                Some(_) => {}
            }
        }
    }

    fn required_table(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
        numeric_pair: bool,
    ) -> Option<Table> {
        match m.get("table") {
            None => {
                self.push(&at.child("table"), IssueKind::TableMissing);
                None
            }
            Some(t) => self.table(t, &at.child("table"), numeric_pair),
        }
    }

    fn scene(&mut self, v: &Value, at: &Loc) -> Option<Scene> {
        let before = self.count();
        let m = self.object(v, at)?;
        let Some(kind) = m.get("kind") else {
            self.push(
                &at.child("kind"),
                IssueKind::MissingField {
                    field: "kind".into(),
                },
            );
            return None;
        };
        let kind = self.string(kind, &at.child("kind"))?;
        let scene = match kind {
            "function_plot" => {
                self.fields(m, at, &["kind", "expr", "x", "y"], &["table"]);
                let e = m
                    .get("expr")
                    .and_then(|v| self.string(v, &at.child("expr")));
                let parsed = e.and_then(|e| match Expr::parse(e, &["x"]) {
                    Ok(p) => Some(p),
                    Err(err) => {
                        self.push(&at.child("expr"), IssueKind::Expr(err));
                        None
                    }
                });
                let x = m
                    .get("x")
                    .and_then(|v| self.range(v, &at.child("x"), MAX_RANGE));
                let y = m
                    .get("y")
                    .and_then(|v| self.range(v, &at.child("y"), MAX_RANGE));
                let table = self.required_table(m, at, true);
                if let (Some(p), Some(t), Some(xr)) = (&parsed, &table, x) {
                    self.check_rows(t, &at.child("table"), Some(xr), |input| {
                        Some(p.eval(&[input]))
                    });
                }
                Scene::FunctionPlot {
                    expr: e?.to_owned(),
                    x: x?,
                    y: y?,
                    table: table?,
                }
            }
            "table_only" => {
                self.fields(m, at, &["kind"], &["table"]);
                Scene::TableOnly {
                    table: self.required_table(m, at, false)?,
                }
            }
            "solid" => {
                self.fields(
                    m,
                    at,
                    &["kind", "shape", "radius_cm", "height_cm"],
                    &["table"],
                );
                let shape = m.get("shape").and_then(|v| {
                    let s = self.string(v, &at.child("shape"))?;
                    match s {
                        "cylinder" => Some(SolidKind::Cylinder),
                        "cone" => Some(SolidKind::Cone),
                        other => {
                            self.push(
                                &at.child("shape"),
                                IssueKind::UnknownScene {
                                    name: truncate(other),
                                },
                            );
                            None
                        }
                    }
                });
                let radius = m
                    .get("radius_cm")
                    .and_then(|v| self.number(v, &at.child("radius_cm"), 1.0, 5.0));
                let height = m
                    .get("height_cm")
                    .and_then(|v| self.number(v, &at.child("height_cm"), 2.0, 9.0));
                let table = self.required_table(m, at, true);
                if let (Some(shape), Some(r), Some(h), Some(t)) = (shape, radius, height, &table) {
                    let x = Range {
                        min: 0.0,
                        max: 100.0,
                    };
                    self.check_rows(t, &at.child("table"), Some(x), |pct| {
                        solid_slice_area(shape, r, h, pct)
                    });
                }
                Scene::Solid {
                    shape: shape?,
                    radius_cm: radius?,
                    height_cm: height?,
                    table: table?,
                }
            }
            other => {
                let Some(kind) = SceneKind::from_name(other) else {
                    self.push(
                        &at.child("kind"),
                        IssueKind::UnknownScene {
                            name: truncate(other),
                        },
                    );
                    return None;
                };
                self.fields(m, at, &["kind", "params"], &["table"]);
                let start = m.get("params").and_then(|v| {
                    let a = self.array(v, &at.child("params"), 0, 8)?;
                    let mut values = Vec::new();
                    for (i, x) in a.iter().enumerate() {
                        match x.as_f64() {
                            Some(x) => values.push(x),
                            None => {
                                self.push(
                                    &at.child("params").idx(i),
                                    IssueKind::WrongType { expected: "number" },
                                );
                                return None;
                            }
                        }
                    }
                    match SceneState::from_f64(kind, &values) {
                        Ok(s) => Some(s),
                        Err(e) => {
                            self.push(&at.child("params"), IssueKind::Scene(e));
                            None
                        }
                    }
                });
                let table = self.required_table(m, at, true);
                if let (Some(s), Some(t)) = (&start, &table) {
                    self.check_rows(t, &at.child("table"), None, |input| s.output_at(input));
                }
                Scene::Model {
                    start: start?,
                    table: Some(table?),
                }
            }
        };
        (self.count() == before).then_some(scene)
    }

    // ---------------------------------------------------------------- answers

    /// Options with valid, distinct keys, and whether the whole list was clean. The keys
    /// stay usable for checking `correct` and `order` even when the list has other issues,
    /// so every issue in an answer is reported in one pass.
    pub(super) fn options(&mut self, v: &Value, at: &Loc) -> Option<(Vec<ChoiceOption>, bool)> {
        let before = self.count();
        let list = self.array(v, at, MIN_OPTIONS, MAX_OPTIONS)?;
        let mut out: Vec<ChoiceOption> = Vec::new();
        for (i, o) in list.iter().enumerate() {
            let at = at.idx(i);
            let Some(m) = self.object(o, &at) else {
                continue;
            };
            self.fields(m, &at, &["key", "text"], &[]);
            let key = m.get("key").and_then(|k| self.string(k, &at.child("key")));
            let key = key.and_then(|k| {
                if check_id(k).is_err() {
                    self.push(&at.child("key"), IssueKind::InvalidKey { key: truncate(k) });
                    None
                } else if out.iter().any(|o| o.key == k) {
                    self.push(
                        &at.child("key"),
                        IssueKind::DuplicateKey { key: k.to_owned() },
                    );
                    None
                } else {
                    Some(k.to_owned())
                }
            });
            let text = m
                .get("text")
                .and_then(|t| self.text(t, &at.child("text"), MAX_OPTION_CHARS));
            if let Some(key) = key {
                out.push(ChoiceOption {
                    key,
                    text: text.unwrap_or_default(),
                });
            }
        }
        let clean = self.count() == before;
        Some((out, clean))
    }

    /// Keys that each name an option, none twice.
    fn selection(
        &mut self,
        v: &Value,
        at: &Loc,
        options: Option<&[ChoiceOption]>,
        min: usize,
    ) -> Option<Vec<String>> {
        let before = self.count();
        let list = self.array(v, at, min, MAX_OPTIONS)?;
        let mut out: Vec<String> = Vec::new();
        for (i, k) in list.iter().enumerate() {
            let at = at.idx(i);
            let Some(k) = self.string(k, &at) else {
                continue;
            };
            if out.iter().any(|o| o == k) {
                self.push(&at, IssueKind::DuplicateKey { key: truncate(k) });
            } else if options.is_some_and(|o| !o.iter().any(|o| o.key == k)) {
                self.push(&at, IssueKind::UnknownKey { key: truncate(k) });
            }
            out.push(k.to_owned());
        }
        (self.count() == before && options.is_some()).then_some(out)
    }

    fn tolerance(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
        name: &'static str,
        max: f64,
        default: f64,
    ) -> Option<f64> {
        match m.get(name) {
            None => Some(default),
            Some(v) => self.number(v, &at.child(name), 0.0, max),
        }
    }

    // size-ok: one flat match with an arm per answer kind; the text kind added one line.
    fn answer(&mut self, v: &Value, at: &Loc, scene: Option<&Scene>) -> Option<Expected> {
        let before = self.count();
        let m = self.object(v, at)?;
        let Some(kind) = m.get("kind") else {
            self.push(
                &at.child("kind"),
                IssueKind::MissingField {
                    field: "kind".into(),
                },
            );
            return None;
        };
        let kind = self.string(kind, &at.child("kind"))?;
        let get = |name: &str| m.get(name);
        let expected = match kind {
            "numeric" => {
                self.fields(m, at, &["kind", "value"], &["abs_tol", "rel_tol", "unit"]);
                let value = get("value").and_then(|v| {
                    self.number(v, &at.child("value"), -MAX_MAGNITUDE, MAX_MAGNITUDE)
                });
                let tolerance = self.tolerance(m, at, "abs_tol", MAX_MAGNITUDE, 0.0);
                let rel_tolerance = self.tolerance(m, at, "rel_tol", MAX_REL_TOLERANCE, 0.0);
                let unit = match get("unit") {
                    None => Some(None),
                    Some(u) => self.string(u, &at.child("unit")).and_then(|u| {
                        if valid_unit(u) {
                            Some(Some(u.to_owned()))
                        } else {
                            self.push(&at.child("unit"), IssueKind::InvalidUnit);
                            None
                        }
                    }),
                };
                Expected::Numeric {
                    value: value?,
                    tolerance: tolerance?,
                    rel_tolerance: rel_tolerance?,
                    unit: unit?,
                }
            }
            "integer" => {
                self.fields(m, at, &["kind", "value"], &[]);
                Expected::Integer {
                    value: get("value").and_then(|v| {
                        self.integer(v, &at.child("value"), -MAX_SAFE_INTEGER, MAX_SAFE_INTEGER)
                    })?,
                }
            }
            "boolean" => {
                self.fields(m, at, &["kind", "value"], &[]);
                Expected::Boolean {
                    value: get("value").and_then(|v| self.boolean(v, &at.child("value")))?,
                }
            }
            "choice" => {
                self.fields(m, at, &["kind", "options", "correct"], &[]);
                let options = get("options").and_then(|v| self.options(v, &at.child("options")));
                let correct = get("correct").and_then(|v| self.string(v, &at.child("correct")));
                if let (Some((o, _)), Some(c)) = (&options, correct)
                    && !o.iter().any(|o| o.key == c)
                {
                    self.push(
                        &at.child("correct"),
                        IssueKind::UnknownKey { key: truncate(c) },
                    );
                }
                Expected::KeyedChoice {
                    options: clean(options)?,
                    correct: correct?.to_owned(),
                }
            }
            "multi_select" => {
                self.fields(m, at, &["kind", "options", "correct"], &[]);
                let options = get("options").and_then(|v| self.options(v, &at.child("options")));
                let correct = get("correct")
                    .and_then(|v| self.selection(v, &at.child("correct"), known(&options), 1));
                Expected::MultiSelect {
                    options: clean(options)?,
                    correct: correct?,
                }
            }
            "sequence" => {
                self.fields(m, at, &["kind", "items", "order"], &[]);
                let items = get("items").and_then(|v| self.options(v, &at.child("items")));
                let order = get("order")
                    .and_then(|v| self.selection(v, &at.child("order"), known(&items), 1));
                if let (Some((i, true)), Some(o)) = (&items, &order)
                    && i.len() != o.len()
                {
                    self.push(&at.child("order"), IssueKind::NotAPermutation);
                }
                Expected::Sequence {
                    items: clean(items)?,
                    order: order?,
                }
            }
            "expression" => {
                self.fields(
                    m,
                    at,
                    &["kind", "expr", "vars"],
                    &["samples", "abs_tol", "rel_tol"],
                );
                let vars = get("vars").and_then(|v| {
                    let at = at.child("vars");
                    let vm = self.object(v, &at)?;
                    if vm.is_empty() || vm.len() > MAX_VARS {
                        self.push(
                            &at,
                            if vm.is_empty() {
                                IssueKind::TooFewItems { min: 1, count: 0 }
                            } else {
                                IssueKind::TooManyItems {
                                    max: MAX_VARS,
                                    count: vm.len(),
                                }
                            },
                        );
                        return None;
                    }
                    let mut names: Vec<&String> = vm.keys().collect();
                    names.sort();
                    let mut out = Vec::new();
                    let mut ok = true;
                    for name in names {
                        let at = at.key(name);
                        if !expr::valid_var_name(name) {
                            self.push(
                                &at,
                                IssueKind::InvalidVariable {
                                    name: truncate(name),
                                },
                            );
                            ok = false;
                            continue;
                        }
                        match self.range(&vm[name.as_str()], &at, MAX_RANGE) {
                            Some(r) => out.push(VarDomain {
                                name: name.clone(),
                                min: r.min,
                                max: r.max,
                            }),
                            None => ok = false,
                        }
                    }
                    ok.then_some(out)
                });
                let text = get("expr").and_then(|v| self.string(v, &at.child("expr")));
                let parsed = match (text, &vars) {
                    (Some(t), Some(vars)) => {
                        let names: Vec<&str> = vars.iter().map(|v| v.name.as_str()).collect();
                        match Expr::parse(t, &names) {
                            Ok(p) => Some(p),
                            Err(e) => {
                                self.push(&at.child("expr"), IssueKind::Expr(e));
                                None
                            }
                        }
                    }
                    _ => None,
                };
                let samples = match get("samples") {
                    None => Some(i64::from(DEFAULT_SAMPLES)),
                    Some(s) => self.integer(
                        s,
                        &at.child("samples"),
                        i64::from(MIN_SAMPLES),
                        i64::from(MAX_SAMPLES),
                    ),
                };
                let tolerance =
                    self.tolerance(m, at, "abs_tol", MAX_MAGNITUDE, DEFAULT_EXPR_TOLERANCE);
                let rel_tolerance =
                    self.tolerance(m, at, "rel_tol", MAX_REL_TOLERANCE, DEFAULT_EXPR_TOLERANCE);
                if let (Some(p), Some(vars), Some(n)) = (&parsed, &vars, samples) {
                    let domains: Vec<(f64, f64)> = vars.iter().map(|v| (v.min, v.max)).collect();
                    let points = expr::sample_points(&domains, n as usize, EXPR_SEED);
                    let c = expr::compare(p, p, &points, 0.0, 0.0);
                    if c.defined * 2 < points.len() {
                        self.push(
                            &at.child("expr"),
                            IssueKind::ExprUndefinedOnDomain {
                                defined: c.defined,
                                samples: points.len(),
                            },
                        );
                    }
                }
                Expected::Expression {
                    expr: text?.to_owned(),
                    vars: vars?,
                    samples: u32::try_from(samples?).ok()?,
                    tolerance: tolerance?,
                    rel_tolerance: rel_tolerance?,
                }
            }
            "text" => self.text_contract(m, at)?,
            "scene" => {
                self.fields(m, at, &["kind", "goal"], &[]);
                let Some(start) = scene.and_then(Scene::start) else {
                    self.push(at, IssueKind::SceneAnswerMismatch);
                    return None;
                };
                let goal = get("goal")
                    .and_then(|g| self.scene_state(g, &at.child("goal"), start.kind()))?;
                if goal.kind() == SceneKind::VertexForm && goal.values()[0] == 0 {
                    self.push(&at.child("goal"), IssueKind::DegenerateGoal);
                } else if start.equivalent(&goal) {
                    self.push(&at.child("goal"), IssueKind::StartEqualsGoal);
                }
                Expected::Scene { goal }
            }
            other => {
                self.push(
                    &at.child("kind"),
                    IssueKind::UnknownAnswerKind {
                        kind: truncate(other),
                    },
                );
                return None;
            }
        };
        (self.count() == before).then_some(expected)
    }

    pub(super) fn scene_state(
        &mut self,
        v: &Value,
        at: &Loc,
        kind: SceneKind,
    ) -> Option<SceneState> {
        let a = self.array(v, at, 0, 8)?;
        let mut values = Vec::new();
        for (i, x) in a.iter().enumerate() {
            match x.as_f64() {
                Some(x) => values.push(x),
                None => {
                    self.push(&at.idx(i), IssueKind::WrongType { expected: "number" });
                    return None;
                }
            }
        }
        match SceneState::from_f64(kind, &values) {
            Ok(s) => Some(s),
            Err(e) => {
                self.push(at, IssueKind::Scene(e));
                None
            }
        }
    }

    /// A catalogued wrong answer in the compact form of its contract's kind.
    /// A `text` contract; the rules of its texts are those of [`contract_faults`].
    fn text_contract(&mut self, m: &Map<String, Value>, at: &Loc) -> Option<Expected> {
        self.fields(
            m,
            at,
            &["kind", "accept", "say"],
            &["alt", "lang", "case_sensitive"],
        );
        let accept = m
            .get("accept")
            .and_then(|v| self.strings(v, &at.child("accept"), 1));
        let alt = match m.get("alt") {
            None => Some(Vec::new()),
            Some(v) => self.strings(v, &at.child("alt"), 0),
        };
        let say = m
            .get("say")
            .and_then(|v| self.string(v, &at.child("say")))
            .map(str::to_owned);
        let lang = match m.get("lang") {
            None => Some(None),
            Some(v) => self
                .string(v, &at.child("lang"))
                .map(|l| Some(l.to_owned())),
        };
        let case_sensitive = match m.get("case_sensitive") {
            None => Some(false),
            Some(v) => self.boolean(v, &at.child("case_sensitive")),
        };
        let (accept, alt, say) = (accept?, alt?, say?);
        let (lang, case_sensitive) = (lang?, case_sensitive?);
        for (field, fault) in contract_faults(&accept, &alt, &say, lang.as_deref(), case_sensitive)
        {
            let at = match field {
                TextField::Accept(i) => at.child("accept").idx(i),
                TextField::Alt(i) => at.child("alt").idx(i),
                TextField::Say => at.child("say"),
                TextField::Lang => at.child("lang"),
            };
            let kind = match fault {
                TextFault::Blank => IssueKind::EmptyText,
                TextFault::TooLong { chars, max } => IssueKind::TextTooLong { chars, max },
                TextFault::Control => IssueKind::ControlCharacter,
                TextFault::ListedTwice => IssueKind::AnswerListedTwice,
                TextFault::SayReveals => IssueKind::SayRevealsAnswer,
                TextFault::Locale => IssueKind::InvalidLocale {
                    found: truncate(lang.as_deref().unwrap_or_default()),
                },
            };
            self.push(&at, kind);
        }
        Some(Expected::Text {
            accept,
            alt,
            say,
            lang,
            case_sensitive,
        })
    }

    /// A list of `min` to [`MAX_TEXT_FORMS`] strings.
    fn strings(&mut self, v: &Value, at: &Loc, min: usize) -> Option<Vec<String>> {
        let list = self.array(v, at, min, MAX_TEXT_FORMS)?;
        let mut out = Vec::new();
        for (i, item) in list.iter().enumerate() {
            out.push(self.string(item, &at.idx(i))?.to_owned());
        }
        Some(out)
    }

    fn compact_answer(&mut self, contract: &Expected, v: &Value, at: &Loc) -> Option<Answer> {
        let keys = |c: &mut Checker| -> Option<Vec<String>> {
            let a = c.array(v, at, 0, MAX_OPTIONS)?;
            let mut out = Vec::new();
            for (i, k) in a.iter().enumerate() {
                out.push(c.string(k, &at.idx(i))?.to_owned());
            }
            Some(out)
        };
        match contract {
            // A task of a pack never has a composite contract: only an instance of a
            // family does, and an instance is not written in a pack.
            Expected::Composite { .. } => None,
            Expected::Scene { goal } => self.scene_state(v, at, goal.kind()).map(Answer::Scene),
            Expected::Choice { .. } => self
                .integer(v, at, 0, i64::from(u32::MAX))
                .map(|i| Answer::Choice { index: i as u32 }),
            Expected::Numeric { .. } => self
                .number(v, at, -MAX_MAGNITUDE, MAX_MAGNITUDE)
                .and_then(Answer::numeric),
            Expected::Integer { .. } => self
                .integer(v, at, -MAX_SAFE_INTEGER, MAX_SAFE_INTEGER)
                .map(|value| Answer::Integer { value }),
            Expected::Boolean { .. } => self.boolean(v, at).map(|value| Answer::Boolean { value }),
            Expected::KeyedChoice { .. } => self
                .string(v, at)
                .map(|k| Answer::Key { key: k.to_owned() }),
            Expected::MultiSelect { .. } => keys(self).map(|keys| Answer::MultiSelect { keys }),
            Expected::Sequence { .. } => keys(self).map(|keys| Answer::Sequence { keys }),
            Expected::Expression { .. } => {
                let s = self.string(v, at)?;
                if s.chars().count() > MAX_EXPR_CHARS {
                    self.push(
                        at,
                        IssueKind::Expr(expr::ExprError::TooLong {
                            chars: s.chars().count(),
                            max: MAX_EXPR_CHARS,
                        }),
                    );
                    return None;
                }
                Some(Answer::Expression { text: s.to_owned() })
            }
            Expected::Text { .. } => {
                let s = self.string(v, at)?;
                if s.chars().count() > MAX_TEXT_ANSWER_CHARS {
                    self.push(
                        at,
                        IssueKind::TextTooLong {
                            chars: s.chars().count(),
                            max: MAX_TEXT_ANSWER_CHARS,
                        },
                    );
                    return None;
                }
                Some(Answer::Text { text: s.to_owned() })
            }
        }
    }

    fn misconceptions(
        &mut self,
        v: &Value,
        at: &Loc,
        contract: Option<&Expected>,
    ) -> Option<Vec<Misconception>> {
        let before = self.count();
        let list = self.array(v, at, 0, MAX_MISCONCEPTIONS)?;
        let mut out: Vec<Misconception> = Vec::new();
        let mut tags: Vec<String> = Vec::new();
        for (i, item) in list.iter().enumerate() {
            let at = at.idx(i);
            let Some(m) = self.object(item, &at) else {
                continue;
            };
            self.fields(m, &at, &["tag", "repair"], &["answers"]);
            let tag = m.get("tag").and_then(|t| self.id(t, &at.child("tag")));
            if let Some(t) = &tag {
                if tags.contains(t) {
                    self.push(
                        &at.child("tag"),
                        IssueKind::DuplicateMisconception { tag: t.clone() },
                    );
                }
                tags.push(t.clone());
            }
            let repair = m
                .get("repair")
                .and_then(|r| self.text(r, &at.child("repair"), MAX_TEXT_CHARS));
            let mut answers = Vec::new();
            if let Some(list) = m
                .get("answers")
                .and_then(|a| self.array(a, &at.child("answers"), 0, MAX_WRONG_ANSWERS))
            {
                for (j, a) in list.iter().enumerate() {
                    let at = at.child("answers").idx(j);
                    let Some(contract) = contract else { continue };
                    let Some(answer) = self.compact_answer(contract, a, &at) else {
                        continue;
                    };
                    match contract.check(&answer) {
                        Err(error) => self.push(
                            &at,
                            IssueKind::MisconceptionAnswerInvalid { index: j, error },
                        ),
                        Ok(v) if v.correct => {
                            self.push(&at, IssueKind::MisconceptionAnswerCorrect { index: j })
                        }
                        Ok(_) => answers.push(answer),
                    }
                }
            }
            if let (Some(tag), Some(repair)) = (tag, repair) {
                out.push(Misconception {
                    tag,
                    repair,
                    answers,
                });
            }
        }
        (self.count() == before).then_some(out)
    }

    // ---------------------------------------------------------------- tasks

    /// The prompt and the hint of a task or of a variant.
    pub(super) fn wording(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
    ) -> (Option<String>, Option<String>) {
        let mut text = |name| {
            m.get(name)
                .and_then(|v| self.text(v, &at.child(name), MAX_TEXT_CHARS))
        };
        (text("prompt"), text("hint"))
    }

    /// The answer contract and the catalogued wrong answers of a task or of a variant.
    /// `scene_ok` is whether the scene, if there is one, has no fault of its own.
    pub(super) fn graded(
        &mut self,
        m: &Map<String, Value>,
        at: &Loc,
        scene: Option<&Scene>,
        scene_ok: bool,
    ) -> (Option<Expected>, Option<Vec<Misconception>>) {
        let answer = match m.get("answer") {
            None => {
                self.push(&at.child("answer"), IssueKind::AnswerMissing);
                None
            }
            // A scene answer needs its scene; skip it when the scene itself failed.
            Some(a) if !scene_ok && a.get("kind").and_then(Value::as_str) == Some("scene") => None,
            Some(a) => self.answer(a, &at.child("answer"), scene),
        };
        if let (Some(s), Some(a)) = (scene, &answer)
            && super::plot_reveals_answer(s, a)
        {
            let field = if matches!(s, Scene::Solid { .. }) {
                "table"
            } else {
                "expr"
            };
            self.push(
                &at.child("scene").child(field),
                IssueKind::SceneRevealsAnswer,
            );
        }
        let misconceptions = match m.get("misconceptions") {
            None => Some(Vec::new()),
            Some(v) => self.misconceptions(v, &at.child("misconceptions"), answer.as_ref()),
        };
        (answer, misconceptions)
    }

    fn task(
        &mut self,
        i: usize,
        v: &Value,
        excerpts: &[(&str, &Location)],
        schema: u64,
    ) -> TaskParts {
        let before = self.count();
        let at = Loc::task(i);
        let mut parts = TaskParts {
            id: None,
            requires: Vec::new(),
            task: None,
        };
        let Some(m) = self.object(v, &at) else {
            return parts;
        };
        let mut required = vec!["id", "title", "prompt", "hint"];
        let mut optional = vec!["requires", "scene", "answer", "misconceptions", "sources"];
        if schema == SCHEMA_V3 {
            required.extend(v3::TASK_REQUIRED);
            optional.extend(v3::TASK_OPTIONAL);
        } else {
            optional.push("variants");
        }
        self.fields(m, &at, &required, &optional);
        let id = m.get("id").and_then(|v| self.id(v, &at.child("id")));
        parts.id = id.clone();
        let title = m
            .get("title")
            .and_then(|v| self.text(v, &at.child("title"), MAX_TITLE_CHARS));
        let (prompt, hint) = self.wording(m, &at);
        if let Some(list) = m
            .get("requires")
            .and_then(|v| self.array(v, &at.child("requires"), 0, MAX_REQUIRES))
        {
            for (k, r) in list.iter().enumerate() {
                let rat = at.child("requires").idx(k);
                let Some(r) = self.id(r, &rat) else { continue };
                if Some(&r) == id.as_ref() {
                    self.push(&rat, IssueKind::SelfPrerequisite);
                } else if parts.requires.contains(&r) {
                    self.push(&rat, IssueKind::DuplicatePrerequisite { id: r });
                } else {
                    parts.requires.push(r);
                }
            }
        }
        let scene_before = self.count();
        let scene = m
            .get("scene")
            .and_then(|v| self.scene(v, &at.child("scene")));
        let scene_ok = self.count() == scene_before;
        let (answer, misconceptions) = self.graded(m, &at, scene.as_ref(), scene_ok);
        let sources = match m.get("sources") {
            None => Some(Vec::new()),
            Some(v) => self.refs(v, &at.child("sources"), excerpts),
        };
        let meta = if schema == SCHEMA_V3 {
            self.task_meta(m, &at)
        } else {
            Some(Meta::default())
        };
        if self.count() != before {
            return parts;
        }
        let (
            Some(meta),
            Some(id),
            Some(title),
            Some(prompt),
            Some(hint),
            Some(answer),
            Some(misconceptions),
            Some(sources),
        ) = (
            meta,
            id,
            title,
            prompt,
            hint,
            answer,
            misconceptions,
            sources,
        )
        else {
            return parts;
        };
        let (Ok(id), Ok(requires)) = (
            TaskId::new(id),
            parts
                .requires
                .iter()
                .map(|r| TaskId::new(r.clone()))
                .collect::<Result<Vec<_>, _>>(),
        ) else {
            return parts;
        };
        parts.task = Some(Task {
            id,
            requires,
            title,
            prompt,
            hint,
            scene,
            answer,
            misconceptions,
            sources,
            meta,
        });
        parts
    }
}

/// Whether the goal task or one of its prerequisites cannot be passed by guessing.
fn has_solid_task(goal: usize, parts: &[TaskParts], edges: &[Vec<usize>]) -> bool {
    let mut seen = vec![false; parts.len()];
    let mut stack = vec![goal];
    while let Some(t) = stack.pop() {
        if std::mem::replace(&mut seen[t], true) {
            continue;
        }
        if let Some(task) = &parts[t].task
            && !is_guessable(&task.answer)
        {
            return true;
        }
        stack.extend(edges[t].iter().copied());
    }
    false
}

/// Validates a schema 2 or 3 document (an object whose `schema` is `schema`).
pub(super) fn parse(value: &Value, options: &CheckOptions, schema: u64) -> Result<Pack, PackError> {
    let mut c = Checker::default();
    let root = Loc::root();
    let Some(m) = value.as_object() else {
        return Err(PackError::Shape {
            message: "a pack must be a JSON object".into(),
        });
    };
    let mut required = vec!["schema", "id", "rev", "locale", "title", "goals", "tasks"];
    let mut optional = vec!["sources"];
    if schema == SCHEMA_V3 {
        required.extend(v3::PACK_REQUIRED);
        optional.extend(v3::PACK_OPTIONAL);
    }
    c.fields(m, &root, &required, &optional);
    let id = m.get("id").and_then(|v| c.id(v, &root.child("id")));
    let rev = m.get("rev").and_then(|v| {
        let at = root.child("rev");
        match c.integer(v, &at, 0, i64::from(u32::MAX))? {
            0 => {
                c.push(&at, IssueKind::ZeroRevision);
                None
            }
            r => u32::try_from(r).ok(),
        }
    });
    let locale = m.get("locale").and_then(|v| {
        let at = root.child("locale");
        let s = c.string(v, &at)?;
        if valid_locale(s) {
            Some(s.to_owned())
        } else {
            c.push(&at, IssueKind::InvalidLocale { found: truncate(s) });
            None
        }
    });
    let title = m
        .get("title")
        .and_then(|v| c.text(v, &root.child("title"), MAX_TITLE_CHARS));
    let sources = match m.get("sources") {
        None => Some(Vec::new()),
        Some(v) => c.sources(v, &root.child("sources")),
    };
    let excerpts: Vec<(&str, &Location)> = sources
        .iter()
        .flatten()
        .flat_map(|s| &s.excerpts)
        .map(|e| (e.id.as_str(), &e.location))
        .collect();

    let mut parts = Vec::new();
    if let Some(v) = m.get("tasks") {
        let at = root.child("tasks");
        match v.as_array() {
            None => c.push(&at, IssueKind::WrongType { expected: "array" }),
            Some(list) => {
                if list.is_empty() {
                    c.push(&at, IssueKind::NoTasks);
                }
                if list.len() > MAX_TASKS {
                    c.push(
                        &at,
                        IssueKind::TooManyTasks {
                            count: list.len(),
                            max: MAX_TASKS,
                        },
                    );
                }
                // `no_tasks` and `too_many_tasks` already say it at the ends.
                let n = list.len();
                if let Some((min, max)) = options.drafted_tasks()
                    && n > 0
                    && n <= MAX_TASKS
                    && !(min..=max).contains(&n)
                {
                    c.push(&at, IssueKind::GeneratedTaskCount { count: n, min, max });
                }
                for (i, t) in list.iter().take(MAX_TASKS).enumerate() {
                    parts.push(c.task(i, t, &excerpts, schema));
                }
            }
        }
    }

    // Task identity.
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, p) in parts.iter().enumerate() {
        if let Some(id) = &p.id {
            if index.contains_key(id.as_str()) {
                c.push(
                    &Loc::task(i).child("id"),
                    IssueKind::DuplicateTask { id: id.clone() },
                );
            } else {
                index.insert(id, i);
            }
        }
    }

    // Goals.
    let mut goal_ids: Vec<String> = Vec::new();
    let mut goal_index: Vec<usize> = Vec::new();
    let mut goals_ok = false;
    if let Some(v) = m.get("goals") {
        let at = root.child("goals");
        let before = c.count();
        match v.as_array() {
            None => c.push(&at, IssueKind::WrongType { expected: "array" }),
            Some(list) if list.is_empty() => c.push(&at, IssueKind::NoGoals),
            Some(list) => {
                if list.len() > MAX_TASKS {
                    c.push(
                        &at,
                        IssueKind::TooManyItems {
                            max: MAX_TASKS,
                            count: list.len(),
                        },
                    );
                }
                for (k, g) in list.iter().take(MAX_TASKS).enumerate() {
                    let gat = at.idx(k);
                    let Some(g) = c.id(g, &gat) else { continue };
                    if goal_ids.contains(&g) {
                        c.push(&gat, IssueKind::DuplicateGoal { id: g });
                    } else if let Some(&i) = index.get(g.as_str()) {
                        goal_ids.push(g);
                        goal_index.push(i);
                    } else {
                        c.push(&gat, IssueKind::UnknownGoal { id: truncate(&g) });
                    }
                }
            }
        }
        goals_ok = c.count() == before;
    }

    // Prerequisite graph.
    let n = parts.len();
    let mut edges = vec![Vec::new(); n];
    let mut broken = vec![false; n];
    for (i, p) in parts.iter().enumerate() {
        for (k, r) in p.requires.iter().enumerate() {
            match index.get(r.as_str()) {
                Some(&j) => edges[i].push(j),
                None => {
                    broken[i] = true;
                    c.push(
                        &Loc::task(i).child("requires").idx(k),
                        IssueKind::UnknownPrerequisite { id: truncate(r) },
                    );
                }
            }
        }
    }
    let report = graph::analyze(&edges, &broken, &goal_index);
    let name = |i: usize| parts[i].id.clone().unwrap_or_default();
    for cycle in &report.cycles {
        c.push(
            &Loc::task(cycle[0]).child("requires"),
            IssueKind::PrerequisiteCycle {
                tasks: cycle.iter().map(|&i| name(i)).collect(),
            },
        );
    }
    for &g in &report.unreachable_goals {
        // goal_index[g] belongs to the g-th accepted goal; find its position in the list.
        let pos = m
            .get("goals")
            .and_then(Value::as_array)
            .and_then(|l| {
                l.iter()
                    .position(|v| v.as_str() == Some(goal_ids[g].as_str()))
            })
            .unwrap_or(g);
        c.push(
            &root.child("goals").idx(pos),
            IssueKind::GoalUnreachable {
                id: goal_ids[g].clone(),
            },
        );
    }
    if !goal_index.is_empty() {
        for &t in &report.orphans {
            // Schema 3: only lesson tasks must lead to a goal.
            if parts[t].task.as_ref().is_none_or(v3::on_the_path) {
                c.push(&Loc::task(t), IssueKind::OrphanTask { id: name(t) });
            }
        }
    }

    // A model-drafted goal must not rest on guessable answers alone (the generated
    // profile only: packs stored or imported under the earlier rules stay readable).
    // Judged only when the graph is sound and every task parsed, so one mistake does
    // not raise a second, derived one.
    if options.generated
        && goals_ok
        && report.cycles.is_empty()
        && report.unreachable_goals.is_empty()
        && parts.iter().all(|p| p.task.is_some())
    {
        for (k, &g) in goal_index.iter().enumerate() {
            if !has_solid_task(g, &parts, &edges) {
                c.push(
                    &root.child("goals").idx(k),
                    IssueKind::GoalOnlyGuessable {
                        id: goal_ids[k].clone(),
                    },
                );
            }
        }
    }
    let variants = if schema == SCHEMA_V3 {
        variants::Variants::new()
    } else {
        variants::read(&mut c, m, &parts)
    };

    let extras = if schema == SCHEMA_V3 {
        v3::extras(&mut c, m, &parts)
    } else {
        v3::Extras::default()
    };
    // Instances are built only from a pack that is sound so far.
    let instances = if c.issues.is_empty() && goals_ok {
        v3::instances(&mut c, &extras, &parts)
    } else {
        Vec::new()
    };

    if !c.issues.is_empty() || !goals_ok {
        return Err(PackError::Invalid { issues: c.issues });
    }
    let tasks: Option<Vec<Task>> = parts.into_iter().map(|p| p.task).collect();
    let goals: Result<Vec<TaskId>, _> = goal_ids.into_iter().map(TaskId::new).collect();
    let (Some(id), Some(rev), Some(locale), Some(title), Some(sources), Some(tasks), Ok(goals)) = (
        id.and_then(|i| PackId::new(i).ok()),
        rev,
        locale,
        title,
        sources,
        tasks,
        goals,
    ) else {
        // Unreachable: every missing part pushed an issue above.
        return Err(PackError::Invalid { issues: c.issues });
    };
    Ok(Pack {
        schema,
        id,
        rev: Revision(rev),
        scene: None,
        locale,
        title,
        goals,
        sources,
        tasks,
        skills: extras.skills,
        hypotheses: extras.hypotheses,
        families: extras.families,
        instances,
        variants,
        digest: String::new(),
    }
    .seal())
}

// -------------------------------------------------------------------- canonical form

pub(super) fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn num(x: f64) -> Value {
    Value::from(if x == 0.0 { 0.0 } else { x })
}

fn options_value(o: &[super::super::answer::ChoiceOption]) -> Value {
    Value::Array(
        o.iter()
            .map(|o| {
                obj(vec![
                    ("key", o.key.as_str().into()),
                    ("text", o.text.as_str().into()),
                ])
            })
            .collect(),
    )
}

fn strings(v: &[String]) -> Value {
    Value::Array(v.iter().map(|s| Value::from(s.as_str())).collect())
}

fn range_value(r: &Range) -> Value {
    Value::Array(vec![num(r.min), num(r.max)])
}

fn table_value(t: &Table) -> Value {
    obj(vec![
        ("caption", t.caption.as_str().into()),
        ("columns", strings(&t.columns)),
        (
            "rows",
            Value::Array(
                t.rows
                    .iter()
                    .map(|r| {
                        Value::Array(
                            r.iter()
                                .map(|c| match c {
                                    Cell::Number(x) => num(*x),
                                    Cell::Text(s) => s.as_str().into(),
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
        ),
    ])
}

fn scene_value(s: &Scene) -> Value {
    match s {
        Scene::Model { start, table } => {
            let mut pairs = vec![
                ("kind", start.kind().name().into()),
                (
                    "params",
                    start.values().iter().map(|&v| Value::from(v)).collect(),
                ),
            ];
            if let Some(t) = table {
                pairs.push(("table", table_value(t)));
            }
            obj(pairs)
        }
        Scene::FunctionPlot { expr, x, y, table } => obj(vec![
            ("kind", "function_plot".into()),
            ("expr", expr.as_str().into()),
            ("x", range_value(x)),
            ("y", range_value(y)),
            ("table", table_value(table)),
        ]),
        Scene::TableOnly { table } => obj(vec![
            ("kind", "table_only".into()),
            ("table", table_value(table)),
        ]),
        Scene::Solid {
            shape,
            radius_cm,
            height_cm,
            table,
        } => obj(vec![
            ("kind", "solid".into()),
            (
                "shape",
                match shape {
                    SolidKind::Cylinder => "cylinder",
                    SolidKind::Cone => "cone",
                }
                .into(),
            ),
            ("radius_cm", num(*radius_cm)),
            ("height_cm", num(*height_cm)),
            ("table", table_value(table)),
        ]),
    }
}

/// Slice area / π of a solid at `pct` percent of its height (the solids lab table).
pub(crate) fn solid_slice_area(shape: SolidKind, r: f64, h: f64, pct: f64) -> Option<f64> {
    let p = SolidParams {
        kind: shape,
        radius_cm: r,
        height_cm: h,
        slice_fraction: pct / 100.0,
        camera: Camera {
            yaw: 0.0,
            pitch: 0.0,
        },
        fallback: Fallback::Table,
    };
    solid::measure(&p).ok().map(|m| m.slice_area_in_pi_cm2)
}

fn answer_value(e: &Expected) -> Value {
    match e {
        // Not reachable from a pack (see `compact_answer`).
        Expected::Composite { .. } => Value::Null,
        Expected::Scene { goal } => obj(vec![
            ("kind", "scene".into()),
            (
                "goal",
                goal.values().iter().map(|&v| Value::from(v)).collect(),
            ),
        ]),
        Expected::Choice { correct, options } => obj(vec![
            ("kind", "choice_index".into()),
            ("correct", Value::from(*correct)),
            ("options", Value::from(*options)),
        ]),
        Expected::Numeric {
            value,
            tolerance,
            rel_tolerance,
            unit,
        } => {
            let mut pairs = vec![
                ("kind", "numeric".into()),
                ("value", num(*value)),
                ("abs_tol", num(*tolerance)),
                ("rel_tol", num(*rel_tolerance)),
            ];
            if let Some(u) = unit {
                pairs.push(("unit", u.as_str().into()));
            }
            obj(pairs)
        }
        Expected::Text {
            accept,
            alt,
            say,
            lang,
            case_sensitive,
        } => {
            let mut pairs = vec![
                ("kind", "text".into()),
                ("accept", strings(accept)),
                ("say", say.as_str().into()),
                ("case_sensitive", Value::from(*case_sensitive)),
            ];
            if !alt.is_empty() {
                pairs.push(("alt", strings(alt)));
            }
            if let Some(l) = lang {
                pairs.push(("lang", l.as_str().into()));
            }
            obj(pairs)
        }
        Expected::Integer { value } => obj(vec![
            ("kind", "integer".into()),
            ("value", Value::from(*value)),
        ]),
        Expected::Boolean { value } => obj(vec![
            ("kind", "boolean".into()),
            ("value", Value::from(*value)),
        ]),
        Expected::KeyedChoice { options, correct } => obj(vec![
            ("kind", "choice".into()),
            ("options", options_value(options)),
            ("correct", correct.as_str().into()),
        ]),
        Expected::MultiSelect { options, correct } => obj(vec![
            ("kind", "multi_select".into()),
            ("options", options_value(options)),
            ("correct", strings(correct)),
        ]),
        Expected::Sequence { items, order } => obj(vec![
            ("kind", "sequence".into()),
            ("items", options_value(items)),
            ("order", strings(order)),
        ]),
        Expected::Expression {
            expr,
            vars,
            samples,
            tolerance,
            rel_tolerance,
        } => obj(vec![
            ("kind", "expression".into()),
            ("expr", expr.as_str().into()),
            (
                "vars",
                Value::Object(
                    vars.iter()
                        .map(|v| (v.name.clone(), Value::Array(vec![num(v.min), num(v.max)])))
                        .collect(),
                ),
            ),
            ("samples", Value::from(*samples)),
            ("abs_tol", num(*tolerance)),
            ("rel_tol", num(*rel_tolerance)),
        ]),
    }
}

fn compact_value(a: &Answer) -> Value {
    match a {
        Answer::Scene(s) => s.values().iter().map(|&v| Value::from(v)).collect(),
        Answer::Choice { index } => Value::from(*index),
        Answer::Numeric { value } => num(*value),
        Answer::Integer { value } => Value::from(*value),
        Answer::Boolean { value } => Value::from(*value),
        Answer::Key { key } => key.as_str().into(),
        Answer::MultiSelect { keys } | Answer::Sequence { keys } => strings(keys),
        Answer::Expression { text } | Answer::Text { text } | Answer::Typed { text, .. } => {
            text.as_str().into()
        }
        // Not reachable from a pack (see `compact_answer`).
        Answer::Composite { .. } | Answer::Unknown => Value::Null,
    }
}

fn location_value(l: &Location) -> Value {
    match l {
        Location::Pages(a, b) => obj(vec![("pages", Value::from(vec![*a, *b]))]),
        Location::Lines(a, b) => obj(vec![("lines", Value::from(vec![*a, *b]))]),
        Location::Section(s) => obj(vec![("section", s.as_str().into())]),
    }
}

/// What a task and a variant have in common: the wording and what is graded.
pub(super) fn graded_pairs(t: &Task) -> Vec<(&'static str, Value)> {
    let mut pairs = vec![
        ("prompt", t.prompt.as_str().into()),
        ("hint", t.hint.as_str().into()),
        ("answer", answer_value(&t.answer)),
    ];
    if !t.misconceptions.is_empty() {
        pairs.push((
            "misconceptions",
            t.misconceptions
                .iter()
                .map(|m| {
                    let mut p = vec![
                        ("tag", m.tag.as_str().into()),
                        ("repair", m.repair.as_str().into()),
                    ];
                    if !m.answers.is_empty() {
                        p.push(("answers", m.answers.iter().map(compact_value).collect()));
                    }
                    obj(p)
                })
                .collect(),
        ));
    }
    pairs
}

fn task_value(t: &Task, variants: &[Task]) -> Value {
    let mut pairs = graded_pairs(t);
    pairs.push(("id", t.id.as_str().into()));
    pairs.push(("title", t.title.as_str().into()));
    if !variants.is_empty() {
        pairs.push(("variants", variants::value(variants)));
    }
    if !t.requires.is_empty() {
        pairs.push((
            "requires",
            t.requires.iter().map(|r| Value::from(r.as_str())).collect(),
        ));
    }
    if let Some(s) = &t.scene {
        pairs.push(("scene", scene_value(s)));
    }
    if !t.sources.is_empty() {
        pairs.push((
            "sources",
            t.sources
                .iter()
                .map(|r| {
                    let mut p = vec![("excerpt", r.excerpt.as_str().into())];
                    if let Some(l) = &r.location {
                        p.push(("location", location_value(l)));
                    }
                    obj(p)
                })
                .collect(),
        ));
    }
    if !t.meta.is_default() {
        v3::meta_pairs(&t.meta, &mut pairs);
    }
    obj(pairs)
}

/// The schema 2 or 3 document of a pack.
pub(super) fn to_value(p: &Pack) -> Value {
    let mut pairs = vec![
        ("schema", Value::from(p.schema)),
        ("id", p.id.as_str().into()),
        ("rev", Value::from(p.rev.0)),
        ("locale", p.locale.as_str().into()),
        ("title", p.title.as_str().into()),
        (
            "goals",
            p.goals.iter().map(|g| Value::from(g.as_str())).collect(),
        ),
        (
            "tasks",
            p.tasks
                .iter()
                .map(|t| task_value(t, p.variants.get(&t.id).map_or(&[], Vec::as_slice)))
                .collect(),
        ),
    ];
    if !p.sources.is_empty() {
        pairs.push((
            "sources",
            p.sources
                .iter()
                .map(|s| {
                    obj(vec![
                        ("id", s.id.as_str().into()),
                        ("title", s.title.as_str().into()),
                        (
                            "excerpts",
                            s.excerpts
                                .iter()
                                .map(|e| {
                                    obj(vec![
                                        ("id", e.id.as_str().into()),
                                        ("text", e.text.as_str().into()),
                                        ("location", location_value(&e.location)),
                                    ])
                                })
                                .collect(),
                        ),
                    ])
                })
                .collect(),
        ));
    }
    if p.schema == SCHEMA_V3 {
        v3::pack_pairs(p, &mut pairs);
    }
    obj(pairs)
}

/// JSON text with object keys sorted and no whitespace, independent of how the JSON map
/// type orders keys (a dependency enabling `preserve_order` cannot change a digest).
pub(super) fn canonical_string(v: &Value) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::from(k.as_str()).to_string());
                out.push(':');
                write_canonical(&m[k.as_str()], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// Keys of a checked option list, for checking `correct` and `order` against.
fn known(options: &Option<(Vec<ChoiceOption>, bool)>) -> Option<&[ChoiceOption]> {
    options.as_ref().map(|(o, _)| o.as_slice())
}

/// The option list, only when it had no issues.
fn clean(options: Option<(Vec<ChoiceOption>, bool)>) -> Option<Vec<ChoiceOption>> {
    options.and_then(|(o, ok)| ok.then_some(o))
}
