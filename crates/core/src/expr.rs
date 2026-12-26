//! A small, safe arithmetic grammar for expression answers and function plots.
//!
//! Nothing here evaluates code: text is tokenized and parsed into a tiny syntax tree of
//! numbers, declared variables, two constants, five operators and seven functions. Any
//! other character or name is refused with a stable code, before evaluation.
//!
//! ```text
//! expr    := term (("+" | "-") term)*
//! term    := unary (("*" | "/") unary | unary)*      juxtaposition multiplies: 2x, 3(x+1)
//! unary   := ("-" | "+") unary | power
//! power   := primary ("^" unary)?                    right-associative: 2^3^2 = 2^9
//! primary := number | constant | variable | function "(" expr ")" | "(" expr ")"
//! number  := digits ["." digits] [("e" | "E") ["+" | "-"] digits]
//! constant:= "pi" | "e"          function := sin cos tan sqrt abs exp ln
//! ```
//!
//! Angles are radians. `×` and `·` are read as `*`, `−` (U+2212) as `-`. Limits: 200
//! characters, 128 syntax nodes, nesting depth 24, at most 3 variables.
//!
//! Two expressions are compared by evaluating both at seeded points inside declared
//! variable domains ([`sample_points`], [`compare`]). Points where the reference is
//! undefined (division by zero, `sqrt` of a negative) are skipped; the pack validator
//! requires the reference to be defined on at least half of them.

use crate::rng::SplitMix64;
use serde::Serialize;
use thiserror::Error;

/// Longest accepted expression, in characters.
pub const MAX_EXPR_CHARS: usize = 200;
/// Most syntax nodes in one expression.
pub const MAX_EXPR_NODES: usize = 128;
/// Deepest nesting of parentheses, function calls and unary signs.
pub const MAX_EXPR_DEPTH: usize = 24;
/// Most variables an expression may use.
pub const MAX_VARS: usize = 3;
/// Longest variable name, in characters.
pub const MAX_VAR_CHARS: usize = 8;
/// Longest number literal, in characters.
const MAX_NUMBER_CHARS: usize = 32;

/// Why a text is not an accepted expression. Positions are character offsets.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ExprError {
    /// Nothing but whitespace.
    #[error("the expression is empty")]
    Empty,
    /// Longer than [`MAX_EXPR_CHARS`].
    #[error("the expression has {chars} characters, more than {max}")]
    TooLong {
        /// Length in characters.
        chars: usize,
        /// Limit.
        max: usize,
    },
    /// A character that is not part of the grammar (`;`, `=`, quotes, brackets, ...).
    #[error("character {token:?} at {at} is not allowed")]
    ForbiddenToken {
        /// The character.
        token: String,
        /// Character offset.
        at: usize,
    },
    /// A name that is neither a declared variable, a constant nor a function.
    #[error("unknown name {name:?} at {at}")]
    UnknownName {
        /// The name (truncated to 16 characters).
        name: String,
        /// Character offset.
        at: usize,
    },
    /// The tokens do not form an expression.
    #[error("syntax error at {at}: expected {expected}")]
    Syntax {
        /// Character offset.
        at: usize,
        /// What the parser expected there.
        expected: &'static str,
    },
    /// A malformed or non-finite number literal.
    #[error("bad number at {at}")]
    BadNumber {
        /// Character offset.
        at: usize,
    },
    /// Nested deeper than [`MAX_EXPR_DEPTH`].
    #[error("nested deeper than {max}")]
    TooDeep {
        /// Limit.
        max: usize,
    },
    /// More than [`MAX_EXPR_NODES`] syntax nodes.
    #[error("more than {max} terms")]
    TooComplex {
        /// Limit.
        max: usize,
    },
}

impl ExprError {
    /// Stable machine code, used in pack issues and answer errors.
    pub fn code(&self) -> &'static str {
        match self {
            ExprError::Empty => "expr_empty",
            ExprError::TooLong { .. } => "expr_too_long",
            ExprError::ForbiddenToken { .. } => "expr_forbidden_token",
            ExprError::UnknownName { .. } => "expr_unknown_name",
            ExprError::Syntax { .. } => "expr_syntax",
            ExprError::BadNumber { .. } => "expr_bad_number",
            ExprError::TooDeep { .. } => "expr_too_deep",
            ExprError::TooComplex { .. } => "expr_too_complex",
        }
    }

    /// Every code [`ExprError::code`] can return.
    pub const CODES: [&'static str; 8] = [
        "expr_empty",
        "expr_too_long",
        "expr_forbidden_token",
        "expr_unknown_name",
        "expr_syntax",
        "expr_bad_number",
        "expr_too_deep",
        "expr_too_complex",
    ];
}

/// Built-in functions. Angles in radians.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    Sin,
    Cos,
    Tan,
    Sqrt,
    Abs,
    Exp,
    Ln,
}

impl Func {
    fn from_name(s: &str) -> Option<Func> {
        Some(match s {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "sqrt" => Func::Sqrt,
            "abs" => Func::Abs,
            "exp" => Func::Exp,
            "ln" => Func::Ln,
            _ => return None,
        })
    }

    fn apply(self, x: f64) -> f64 {
        match self {
            Func::Sin => x.sin(),
            Func::Cos => x.cos(),
            Func::Tan => x.tan(),
            Func::Sqrt => x.sqrt(),
            Func::Abs => x.abs(),
            Func::Exp => x.exp(),
            Func::Ln => x.ln(),
        }
    }
}

/// Names that can never be variables.
pub fn is_reserved(name: &str) -> bool {
    matches!(name, "pi" | "e") || Func::from_name(name).is_some()
}

/// Whether `name` is an acceptable variable name: 1 to [`MAX_VAR_CHARS`] ASCII letters,
/// digits or `_`, starting with a letter, and not a constant or function name.
pub fn valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().count() <= MAX_VAR_CHARS
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !is_reserved(name)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Num(f64),
    Var(usize),
    Neg(Box<Node>),
    Bin(Op, Box<Node>, Box<Node>),
    Call(Func, Box<Node>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Name(String),
    Op(char),
    Open,
    Close,
}

/// A parsed expression over a fixed list of variables.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    root: Node,
    vars: usize,
}

/// Splits `text` into tokens. Names are checked here, against the declared variables,
/// constants and functions, so the first error reported is the leftmost one: for
/// `Math.pow(x)` that is the unknown name `Math`, not the `.` after it.
fn tokenize(text: &str, vars: &[&str]) -> Result<Vec<(Tok, usize)>, ExprError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' => i += 1,
            '+' | '-' | '*' | '/' | '^' | '×' | '·' | '−' => {
                let op = match c {
                    '×' | '·' => '*',
                    '−' => '-',
                    other => other,
                };
                out.push((Tok::Op(op), i));
                i += 1;
            }
            '(' => {
                out.push((Tok::Open, i));
                i += 1;
            }
            ')' => {
                out.push((Tok::Close, i));
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                // An exponent only when a digit follows `e`, `e+` or `e-`; otherwise `2e`
                // is 2 times the constant e.
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut j = i + 1;
                    if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                        j += 1;
                    }
                    if j < chars.len() && chars[j].is_ascii_digit() {
                        i = j;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let lit: String = chars[start..i].iter().collect();
                if lit.chars().count() > MAX_NUMBER_CHARS || lit.starts_with('.') {
                    return Err(ExprError::BadNumber { at: start });
                }
                match lit.parse::<f64>() {
                    Ok(v) if v.is_finite() => out.push((Tok::Num(v), start)),
                    _ => return Err(ExprError::BadNumber { at: start }),
                }
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                if !is_reserved(&name) && !vars.contains(&name.as_str()) {
                    return Err(ExprError::UnknownName {
                        name: name.chars().take(16).collect(),
                        at: start,
                    });
                }
                out.push((Tok::Name(name), start));
            }
            other => {
                return Err(ExprError::ForbiddenToken {
                    token: other.to_string(),
                    at: i,
                });
            }
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: Vec<(Tok, usize)>,
    pos: usize,
    end: usize,
    vars: &'a [&'a str],
    nodes: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|(t, _)| t)
    }

    fn at(&self) -> usize {
        self.toks.get(self.pos).map_or(self.end, |(_, at)| *at)
    }

    fn node(&mut self, n: Node) -> Result<Node, ExprError> {
        self.nodes += 1;
        if self.nodes > MAX_EXPR_NODES {
            return Err(ExprError::TooComplex {
                max: MAX_EXPR_NODES,
            });
        }
        Ok(n)
    }

    fn enter(&mut self) -> Result<(), ExprError> {
        self.depth += 1;
        if self.depth > MAX_EXPR_DEPTH {
            return Err(ExprError::TooDeep {
                max: MAX_EXPR_DEPTH,
            });
        }
        Ok(())
    }

    fn expr(&mut self) -> Result<Node, ExprError> {
        let mut left = self.term()?;
        while let Some(Tok::Op(c @ ('+' | '-'))) = self.peek() {
            let op = if *c == '+' { Op::Add } else { Op::Sub };
            self.pos += 1;
            let right = self.term()?;
            left = self.node(Node::Bin(op, Box::new(left), Box::new(right)))?;
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Node, ExprError> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op('*')) => {
                    self.pos += 1;
                    Op::Mul
                }
                Some(Tok::Op('/')) => {
                    self.pos += 1;
                    Op::Div
                }
                // Juxtaposition: a primary right after a primary multiplies.
                Some(Tok::Num(_) | Tok::Name(_) | Tok::Open) => Op::Mul,
                _ => return Ok(left),
            };
            let right = self.unary()?;
            left = self.node(Node::Bin(op, Box::new(left), Box::new(right)))?;
        }
    }

    fn unary(&mut self) -> Result<Node, ExprError> {
        match self.peek() {
            Some(Tok::Op(c @ ('-' | '+'))) => {
                let neg = *c == '-';
                self.pos += 1;
                self.enter()?;
                let inner = self.unary()?;
                self.depth -= 1;
                if neg {
                    self.node(Node::Neg(Box::new(inner)))
                } else {
                    Ok(inner)
                }
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<Node, ExprError> {
        let base = self.primary()?;
        if let Some(Tok::Op('^')) = self.peek() {
            self.pos += 1;
            self.enter()?;
            let exp = self.unary()?;
            self.depth -= 1;
            return self.node(Node::Bin(Op::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn group(&mut self) -> Result<Node, ExprError> {
        // Called with the cursor on "(".
        self.pos += 1;
        self.enter()?;
        let inner = self.expr()?;
        self.depth -= 1;
        match self.peek() {
            Some(Tok::Close) => {
                self.pos += 1;
                Ok(inner)
            }
            _ => Err(ExprError::Syntax {
                at: self.at(),
                expected: "\")\"",
            }),
        }
    }

    fn primary(&mut self) -> Result<Node, ExprError> {
        let at = self.at();
        match self.peek().cloned() {
            Some(Tok::Num(v)) => {
                self.pos += 1;
                self.node(Node::Num(v))
            }
            Some(Tok::Open) => self.group(),
            Some(Tok::Name(name)) => {
                self.pos += 1;
                if let Some(f) = Func::from_name(&name) {
                    if self.peek() != Some(&Tok::Open) {
                        return Err(ExprError::Syntax {
                            at: self.at(),
                            expected: "\"(\" after a function name",
                        });
                    }
                    let arg = self.group()?;
                    return self.node(Node::Call(f, Box::new(arg)));
                }
                match name.as_str() {
                    "pi" => return self.node(Node::Num(std::f64::consts::PI)),
                    "e" => return self.node(Node::Num(std::f64::consts::E)),
                    _ => {}
                }
                match self.vars.iter().position(|v| *v == name) {
                    Some(i) => self.node(Node::Var(i)),
                    None => Err(ExprError::UnknownName {
                        name: name.chars().take(16).collect(),
                        at,
                    }),
                }
            }
            _ => Err(ExprError::Syntax {
                at,
                expected: "a number, a name or \"(\"",
            }),
        }
    }
}

impl Expr {
    /// Parses `text` with the variables `vars` (in evaluation order). Never panics.
    pub fn parse(text: &str, vars: &[&str]) -> Result<Expr, ExprError> {
        let chars = text.chars().count();
        if chars > MAX_EXPR_CHARS {
            return Err(ExprError::TooLong {
                chars,
                max: MAX_EXPR_CHARS,
            });
        }
        if text.trim().is_empty() {
            return Err(ExprError::Empty);
        }
        let toks = tokenize(text, vars)?;
        let mut p = Parser {
            toks,
            pos: 0,
            end: chars,
            vars,
            nodes: 0,
            depth: 0,
        };
        let root = p.expr()?;
        if p.pos != p.toks.len() {
            return Err(ExprError::Syntax {
                at: p.at(),
                expected: "an operator or the end",
            });
        }
        Ok(Expr {
            root,
            vars: vars.len(),
        })
    }

    /// Number of variables the expression was parsed with.
    pub fn arity(&self) -> usize {
        self.vars
    }

    /// The value at `point` (one value per variable). NaN or infinite where undefined;
    /// a missing coordinate reads as NaN.
    pub fn eval(&self, point: &[f64]) -> f64 {
        eval(&self.root, point)
    }
}

fn eval(n: &Node, p: &[f64]) -> f64 {
    match n {
        Node::Num(v) => *v,
        Node::Var(i) => p.get(*i).copied().unwrap_or(f64::NAN),
        Node::Neg(a) => -eval(a, p),
        Node::Call(f, a) => f.apply(eval(a, p)),
        Node::Bin(op, a, b) => {
            let (x, y) = (eval(a, p), eval(b, p));
            match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => x / y,
                Op::Pow => x.powf(y),
            }
        }
    }
}

/// `count` points drawn uniformly from the boxes `domains` (`(min, max)` per variable)
/// with a seeded generator: the same arguments give the same points on every target.
pub fn sample_points(domains: &[(f64, f64)], count: usize, seed: u64) -> Vec<Vec<f64>> {
    let mut rng = SplitMix64::new(seed);
    (0..count)
        .map(|_| {
            domains
                .iter()
                .map(|&(lo, hi)| {
                    // 53 random bits give a uniform value in [0, 1).
                    let u = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                    lo + u * (hi - lo)
                })
                .collect()
        })
        .collect()
}

/// Whether `given` is within `max(abs_tol, rel_tol · |expected|)` of `expected`.
pub fn close(expected: f64, given: f64, abs_tol: f64, rel_tol: f64) -> bool {
    (given - expected).abs() <= abs_tol.max(rel_tol * expected.abs())
}

/// Result of comparing two expressions at sample points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comparison {
    /// Points where the reference is defined (finite).
    pub defined: usize,
    /// Of those, points where the other expression agrees within tolerance.
    pub agreeing: usize,
}

impl Comparison {
    /// Every defined point agrees and at least one point is defined.
    pub fn equivalent(&self) -> bool {
        self.defined > 0 && self.agreeing == self.defined
    }
}

/// Compares `other` with `reference` at `points`. A point counts only where the
/// reference is finite; there `other` must be finite and close.
pub fn compare(
    reference: &Expr,
    other: &Expr,
    points: &[Vec<f64>],
    abs_tol: f64,
    rel_tol: f64,
) -> Comparison {
    let mut c = Comparison {
        defined: 0,
        agreeing: 0,
    };
    for p in points {
        let r = reference.eval(p);
        if !r.is_finite() {
            continue;
        }
        c.defined += 1;
        let o = other.eval(p);
        if o.is_finite() && close(r, o, abs_tol, rel_tol) {
            c.agreeing += 1;
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val(text: &str, vars: &[&str], at: &[f64]) -> f64 {
        Expr::parse(text, vars).expect("parses").eval(at)
    }

    #[test]
    fn precedence_and_associativity() {
        assert_eq!(val("1+2*3", &[], &[]), 7.0);
        assert_eq!(val("(1+2)*3", &[], &[]), 9.0);
        assert_eq!(val("2^3^2", &[], &[]), 512.0);
        assert_eq!(val("-2^2", &[], &[]), -4.0);
        assert_eq!(val("2^-1", &[], &[]), 0.5);
        assert_eq!(val("8/4/2", &[], &[]), 1.0);
        assert_eq!(val("10-4-3", &[], &[]), 3.0);
        assert_eq!(val("--3", &[], &[]), 3.0);
    }

    #[test]
    fn variables_constants_and_functions() {
        assert_eq!(val("2*x+1", &["x"], &[3.0]), 7.0);
        assert_eq!(val("x*y", &["x", "y"], &[2.0, 5.0]), 10.0);
        assert!((val("sin(pi/2)", &[], &[]) - 1.0).abs() < 1e-15);
        assert_eq!(val("sqrt(16)+abs(-2)", &[], &[]), 6.0);
        assert!((val("ln(e)", &[], &[]) - 1.0).abs() < 1e-15);
        assert!((val("exp(0)+cos(0)+tan(0)", &[], &[]) - 2.0).abs() < 1e-15);
        assert_eq!(val("U/4", &["U"], &[12.0]), 3.0);
    }

    #[test]
    fn implicit_multiplication_and_unicode_operators() {
        assert_eq!(val("2x", &["x"], &[4.0]), 8.0);
        assert_eq!(val("3(x+1)", &["x"], &[1.0]), 6.0);
        assert_eq!(val("(x+1)(x-1)", &["x"], &[3.0]), 8.0);
        assert!((val("2pi", &[], &[]) - 2.0 * std::f64::consts::PI).abs() < 1e-15);
        assert_eq!(val("2 × 3 · 4 − 1", &[], &[]), 23.0);
        // `2e` is 2 times e; `2e3` is two thousand.
        assert!((val("2e", &[], &[]) - 2.0 * std::f64::consts::E).abs() < 1e-15);
        assert_eq!(val("2e3", &[], &[]), 2000.0);
        assert_eq!(val("1.5E-1", &[], &[]), 0.15);
    }

    #[test]
    fn forbidden_tokens_are_refused_with_their_code() {
        for (text, ch) in [
            ("x; drop", ";"),
            ("x = 1", "="),
            ("\"x\"", "\""),
            ("x[0]", "["),
            ("{x}", "{"),
            ("x, y", ","),
            ("a`b`", "`"),
            ("x\\n", "\\"),
            ("$x", "$"),
            ("x!", "!"),
            ("<script>", "<"),
        ] {
            let e = Expr::parse(text, &["x", "a"]).expect_err(text);
            assert_eq!(e.code(), "expr_forbidden_token", "{text}: {e:?}");
            assert!(
                matches!(&e, ExprError::ForbiddenToken { token, .. } if token == ch),
                "{text}: {e:?}"
            );
        }
    }

    #[test]
    fn unknown_names_are_refused() {
        for text in [
            "eval(x)",
            "alert(1)",
            "window",
            "y+1",
            "constructor",
            "__proto__",
            "xx",
        ] {
            let e = Expr::parse(text, &["x"]).expect_err(text);
            assert!(
                matches!(e.code(), "expr_unknown_name" | "expr_forbidden_token"),
                "{text}: {e:?}"
            );
        }
        assert_eq!(
            Expr::parse("process", &["x"]).expect_err("name").code(),
            "expr_unknown_name"
        );
        // The leftmost problem is reported, whatever follows it.
        assert_eq!(
            Expr::parse("Math.pow(x, 2)", &["x"]),
            Err(ExprError::UnknownName {
                name: "Math".into(),
                at: 0
            })
        );
        assert_eq!(
            Expr::parse("x; fetch(x)", &["x"]),
            Err(ExprError::ForbiddenToken {
                token: ";".into(),
                at: 1
            })
        );
    }

    #[test]
    fn syntax_errors() {
        for text in [
            "", "  ", "1+", "(1+2", "1+2)", "*3", "sin x", "sin", "2^", "()",
        ] {
            let e = Expr::parse(text, &["x"]).expect_err(text);
            assert!(
                matches!(e.code(), "expr_syntax" | "expr_empty"),
                "{text}: {e:?}"
            );
        }
        assert_eq!(
            Expr::parse("1..2", &[]).expect_err("bad number").code(),
            "expr_bad_number"
        );
        assert_eq!(
            Expr::parse(".5", &[]).expect_err("bad number").code(),
            "expr_bad_number"
        );
        assert_eq!(
            Expr::parse("1e999", &[]).expect_err("overflow").code(),
            "expr_bad_number"
        );
    }

    #[test]
    fn limits_hold_without_stack_overflow() {
        let long = "1+".repeat(150) + "1";
        assert_eq!(
            Expr::parse(&long, &[]).expect_err("long").code(),
            "expr_too_long"
        );
        let deep = format!("{}1{}", "(".repeat(30), ")".repeat(30));
        assert_eq!(
            Expr::parse(&deep, &[]).expect_err("deep").code(),
            "expr_too_deep"
        );
        let negs = format!("{}1", "-".repeat(60));
        assert_eq!(
            Expr::parse(&negs, &[]).expect_err("negs").code(),
            "expr_too_deep"
        );
        let pows = format!("{}2", "2^".repeat(40));
        assert_eq!(
            Expr::parse(&pows, &[]).expect_err("pows").code(),
            "expr_too_deep"
        );
        let wide = "x*".repeat(90) + "x";
        assert_eq!(
            Expr::parse(&wide, &["x"]).expect_err("wide").code(),
            "expr_too_complex"
        );
        assert!(Expr::parse(&"x+".repeat(60).add_one(), &["x"]).is_ok());
    }

    trait AddOne {
        fn add_one(self) -> String;
    }
    impl AddOne for String {
        fn add_one(self) -> String {
            self + "1"
        }
    }

    #[test]
    fn variable_names() {
        assert!(valid_var_name("x") && valid_var_name("U") && valid_var_name("t_2"));
        for bad in ["", "2x", "pi", "e", "sin", "_x", "toolongname", "x-y"] {
            assert!(!valid_var_name(bad), "{bad}");
        }
    }

    #[test]
    fn sampling_is_seeded_and_in_domain() {
        let a = sample_points(&[(-3.0, 3.0), (0.0, 1.0)], 16, 7);
        let b = sample_points(&[(-3.0, 3.0), (0.0, 1.0)], 16, 7);
        assert_eq!(a, b);
        assert_ne!(a, sample_points(&[(-3.0, 3.0), (0.0, 1.0)], 16, 8));
        assert!(
            a.iter()
                .all(|p| (-3.0..3.0).contains(&p[0]) && (0.0..1.0).contains(&p[1]))
        );
    }

    #[test]
    fn comparison_by_sampling() {
        let pts = sample_points(&[(-5.0, 5.0)], 16, 1);
        let r = Expr::parse("(x-2)^2-1", &["x"]).expect("ok");
        let same = Expr::parse("x^2-4x+3", &["x"]).expect("ok");
        let other = Expr::parse("(x+2)^2-1", &["x"]).expect("ok");
        assert!(compare(&r, &same, &pts, 1e-9, 1e-9).equivalent());
        assert!(!compare(&r, &other, &pts, 1e-9, 1e-9).equivalent());
        // Undefined reference points are skipped; undefined answers where the reference
        // is defined disagree.
        let pts = sample_points(&[(-1.0, 1.0)], 32, 3);
        let r = Expr::parse("sqrt(x)", &["x"]).expect("ok");
        let c = compare(&r, &r, &pts, 0.0, 0.0);
        assert!(c.defined > 0 && c.defined < 32 && c.equivalent());
        let one_over = Expr::parse("1/x", &["x"]).expect("ok");
        let zero = Expr::parse("0*x", &["x"]).expect("ok");
        assert!(!compare(&zero, &one_over, &[vec![0.0]], 0.0, 0.0).equivalent());
    }

    #[test]
    fn closeness() {
        assert!(close(3.0, 3.0005, 0.001, 0.0));
        assert!(!close(3.0, 3.002, 0.001, 0.0));
        assert!(close(1000.0, 1009.0, 0.0, 0.01));
        assert!(close(0.0, 0.0, 0.0, 0.0));
    }
}
