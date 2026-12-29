//! Expressions of scalar nodes (ARCHITECTURE.md §4.1, ADR-0027): numbers, names, `+ − × ÷`,
//! unary minus, parentheses, the functions `sqrt abs exp ln sin cos tan asin acos atan`
//! of one argument and `min max pow atan2` of two, and the constant `pi`. Nothing more:
//! no branch, loop or definition.
//!
//! The text is untrusted (CODING.md Rule 3): it is read into tokens, then by the
//! shunting-yard algorithm into a program in postfix order, which a stack evaluates. Both
//! are iterative (CODING.md Rule 15) and bounded by the text's length, its tokens and its
//! nesting (Rule 16). Unary minus binds tighter than `×` and `÷`, which bind tighter than
//! `+` and `−`; every binary operator is left-associative.
//!
//! An expression is written back as the text it was read from. Written fully parenthesized,
//! a chain of 500 additions read within the limits would nest 500 deep and be refused when
//! read back, as the fuzzer `parse_expression` found (2026-10-24).

use core::cmp::Ordering;
use core::fmt;

/// The most bytes an expression's text may hold.
pub const MAX_LENGTH: usize = 4096;
/// The most tokens an expression may hold.
pub const MAX_TOKENS: usize = 1024;
/// The most parentheses an expression may nest.
pub const MAX_DEPTH: usize = 64;

/// What went wrong in reading or evaluating an expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprErrorKind {
    /// A token where another was needed, or the text's end too soon.
    Unexpected,
    /// A parenthesis without its partner.
    Unbalanced,
    /// A name followed by `(` that is no function.
    UnknownFunction(String),
    /// A name the evaluation was given no value for.
    UnknownName(String),
    /// A function given another number of arguments than it takes.
    WrongArity {
        /// The function.
        function: &'static str,
        /// The arguments it takes.
        expected: usize,
        /// The arguments it was given.
        found: usize,
    },
    /// Longer than [`MAX_LENGTH`] bytes or [`MAX_TOKENS`] tokens.
    TooLong,
    /// Nested deeper than [`MAX_DEPTH`].
    TooDeep,
    /// A number, or the value, neither finite nor a number.
    NotFinite,
}

/// An expression's error, at a byte of its text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("expression, at byte {at}: {kind:?}")]
pub struct ExprError {
    /// The byte of the text where it was found.
    pub at: usize,
    /// What went wrong.
    pub kind: ExprErrorKind,
}

/// The functions an expression may call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Function {
    Sqrt,
    Abs,
    Exp,
    Ln,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Min,
    Max,
    Pow,
    Atan2,
}

impl Function {
    const ALL: [Self; 14] = [
        Self::Sqrt,
        Self::Abs,
        Self::Exp,
        Self::Ln,
        Self::Sin,
        Self::Cos,
        Self::Tan,
        Self::Asin,
        Self::Acos,
        Self::Atan,
        Self::Min,
        Self::Max,
        Self::Pow,
        Self::Atan2,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Sqrt => "sqrt",
            Self::Abs => "abs",
            Self::Exp => "exp",
            Self::Ln => "ln",
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Asin => "asin",
            Self::Acos => "acos",
            Self::Atan => "atan",
            Self::Min => "min",
            Self::Max => "max",
            Self::Pow => "pow",
            Self::Atan2 => "atan2",
        }
    }

    const fn arity(self) -> usize {
        match self {
            Self::Min | Self::Max | Self::Pow | Self::Atan2 => 2,
            Self::Sqrt
            | Self::Abs
            | Self::Exp
            | Self::Ln
            | Self::Sin
            | Self::Cos
            | Self::Tan
            | Self::Asin
            | Self::Acos
            | Self::Atan => 1,
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    /// A one-operand function's value and tangent (ADR-0055): none where its operand has none,
    /// however steep the function is there.
    fn tangent1(self, (a, da): (f64, f64)) -> (f64, f64) {
        let v = self.apply(a, 0.0);
        if da == 0.0 {
            return (v, 0.0);
        }
        let d = match self {
            Self::Sqrt => da / (2.0 * v),
            Self::Abs => {
                if a > 0.0 || (a == 0.0 && da >= 0.0) {
                    da
                } else {
                    -da
                }
            }
            Self::Exp => v * da,
            Self::Ln => da / a,
            Self::Sin => a.cos() * da,
            Self::Cos => -a.sin() * da,
            Self::Tan => da / (a.cos() * a.cos()),
            Self::Asin => da / ((1.0 - a) * (1.0 + a)).sqrt(),
            Self::Acos => -da / ((1.0 - a) * (1.0 + a)).sqrt(),
            Self::Atan => {
                let h = a.hypot(1.0);
                da / h / h
            }
            Self::Min | Self::Max | Self::Pow | Self::Atan2 => f64::NAN,
        };
        (v, d)
    }

    /// A two-operand function's value and tangent, a tie of a min's or a max's values
    /// one-sided towards a larger parameter, and one that is no number passed over as the
    /// value passes it over (ADR-0055).
    fn tangent2(self, (a, da): (f64, f64), (b, db): (f64, f64)) -> (f64, f64) {
        let v = self.apply(a, b);
        if da == 0.0 && db == 0.0 {
            return (v, 0.0);
        }
        let d = match self {
            // By value, then by tangent: the dual's order.
            Self::Min | Self::Max => {
                let least = matches!(self, Self::Min);
                let order = if least { a.partial_cmp(&b) } else { b.partial_cmp(&a) };
                match order {
                    Some(Ordering::Less) => da,
                    Some(Ordering::Greater) => db,
                    Some(Ordering::Equal) if da.is_nan() => da,
                    Some(Ordering::Equal) if (if least { da <= db } else { da >= db }) => da,
                    None if b.is_nan() => da,
                    Some(Ordering::Equal) | None => db,
                }
            }
            Self::Pow => {
                // x⁰ is 1 at every x, and 0ⁿ is 0 at every n above 0.
                let by_base = if b == 0.0 { 0.0 } else { along(da, b * a.powf(b - 1.0)) };
                let flat = a == 0.0 && b > 0.0;
                let by_exponent = if flat { 0.0 } else { along(db, v * a.ln()) };
                by_base + by_exponent
            }
            Self::Atan2 => {
                let h = a.hypot(b);
                (along(da, b / h) - along(db, a / h)) / h
            }
            Self::Sqrt
            | Self::Abs
            | Self::Exp
            | Self::Ln
            | Self::Sin
            | Self::Cos
            | Self::Tan
            | Self::Asin
            | Self::Acos
            | Self::Atan => f64::NAN,
        };
        (v, d)
    }

    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Sqrt => a.sqrt(),
            Self::Abs => a.abs(),
            Self::Exp => a.exp(),
            Self::Ln => a.ln(),
            Self::Sin => a.sin(),
            Self::Cos => a.cos(),
            Self::Tan => a.tan(),
            Self::Asin => a.asin(),
            Self::Acos => a.acos(),
            Self::Atan => a.atan(),
            Self::Min => a.min(b),
            Self::Max => a.max(b),
            Self::Pow => a.powf(b),
            Self::Atan2 => a.atan2(b),
        }
    }
}

/// A tangent `d` times the derivative `by`: none where `d` is none, whatever `by` is, as
/// what does not move carries nothing (ADR-0055).
fn along(d: f64, by: f64) -> f64 {
    if d == 0.0 { 0.0 } else { d * by }
}

/// A binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Binary {
    const fn precedence(self) -> u8 {
        match self {
            Self::Add | Self::Subtract => 1,
            Self::Multiply | Self::Divide => 2,
        }
    }
}

/// Unary minus's precedence: above every binary operator's.
const NEGATE: u8 = 3;

/// One step of a program in postfix order.
#[derive(Debug, Clone, PartialEq)]
enum Op {
    Number(f64),
    Name(String),
    Pi,
    Negate,
    Binary(Binary),
    Call(Function),
}

/// A token, and the byte where it starts.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Word(String),
    Binary(Binary),
    Open,
    Close,
    Comma,
}

/// An expression, read and checked.
#[derive(Debug, Clone)]
pub struct Expression {
    /// The text it was read from.
    text: String,
    /// The program in postfix order, each step with the byte of the text it came from.
    program: Vec<(Op, usize)>,
}

impl PartialEq for Expression {
    /// Two expressions are equal when their programs are, however their texts are spaced.
    fn eq(&self, other: &Self) -> bool {
        self.program.len() == other.program.len()
            && self.program.iter().zip(&other.program).all(|((a, _), (b, _))| match (a, b) {
                (Op::Number(x), Op::Number(y)) => x.to_bits() == y.to_bits(),
                _ => a == b,
            })
    }
}

/// An entry of the operator stack while reading.
enum Pending {
    Negate(usize),
    Binary(Binary, usize),
    /// An opening parenthesis, and if it opens a call, the function and its arguments so far.
    Open(usize, Option<(Function, usize)>),
}

/// The shunting-yard algorithm's state: the program so far, the pending operators, and how
/// deep the open parentheses nest.
#[derive(Default)]
struct Reader {
    program: Vec<(Op, usize)>,
    stack: Vec<Pending>,
    depth: usize,
}

impl Reader {
    /// Opens a parenthesis at `at`, a call's if `call` names its function.
    fn open(&mut self, at: usize, call: Option<Function>) -> Result<(), ExprError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ExprError { at, kind: ExprErrorKind::TooDeep });
        }
        self.stack.push(Pending::Open(at, call.map(|f| (f, 1))));
        Ok(())
    }

    /// Reads `token` where an operand is due, `opens` telling whether `(` follows it:
    /// whether an operand was read, so that an operator is due next.
    fn operand(&mut self, token: Token, at: usize, opens: bool) -> Result<bool, ExprError> {
        let unexpected = ExprError { at, kind: ExprErrorKind::Unexpected };
        match token {
            Token::Number(n) => self.program.push((Op::Number(n), at)),
            Token::Word(word) => match (opens, Function::named(&word)) {
                (true, Some(function)) => {
                    self.open(at, Some(function))?;
                    return Ok(false);
                }
                (true, None) => {
                    return Err(ExprError { at, kind: ExprErrorKind::UnknownFunction(word) });
                }
                (false, Some(_)) => return Err(unexpected),
                (false, None) if word == "pi" => self.program.push((Op::Pi, at)),
                (false, None) => self.program.push((Op::Name(word), at)),
            },
            Token::Binary(Binary::Subtract) => {
                self.stack.push(Pending::Negate(at));
                return Ok(false);
            }
            Token::Open => {
                self.open(at, None)?;
                return Ok(false);
            }
            Token::Binary(_) | Token::Close | Token::Comma => return Err(unexpected),
        }
        Ok(true)
    }

    /// Reads `token` where an operator is due: whether an operator is still due.
    fn operator(&mut self, token: Token, at: usize) -> Result<bool, ExprError> {
        let unexpected = ExprError { at, kind: ExprErrorKind::Unexpected };
        match token {
            Token::Binary(binary) => {
                unwind(&mut self.stack, &mut self.program, binary.precedence());
                self.stack.push(Pending::Binary(binary, at));
                Ok(false)
            }
            Token::Comma => {
                unwind(&mut self.stack, &mut self.program, 0);
                match self.stack.last_mut() {
                    Some(Pending::Open(_, Some((_, args)))) => *args += 1,
                    _ => return Err(unexpected),
                }
                Ok(false)
            }
            Token::Close => {
                unwind(&mut self.stack, &mut self.program, 0);
                let Some(Pending::Open(open, call)) = self.stack.pop() else {
                    return Err(ExprError { at, kind: ExprErrorKind::Unbalanced });
                };
                self.depth = self.depth.saturating_sub(1);
                if let Some((function, found)) = call {
                    if found != function.arity() {
                        let (expected, function) = (function.arity(), function.name());
                        let kind = ExprErrorKind::WrongArity { function, expected, found };
                        return Err(ExprError { at: open, kind });
                    }
                    self.program.push((Op::Call(function), open));
                }
                Ok(true)
            }
            Token::Number(_) | Token::Word(_) | Token::Open => Err(unexpected),
        }
    }
}

impl Expression {
    /// Reads `text`.
    ///
    /// # Errors
    ///
    /// An [`ExprError`] naming the byte and what is wrong: a token out of place, an
    /// unbalanced parenthesis, an unknown function or the wrong number of arguments, a
    /// number not finite, or past the limits.
    pub fn parse(text: &str) -> Result<Self, ExprError> {
        if text.len() > MAX_LENGTH {
            return Err(ExprError { at: MAX_LENGTH, kind: ExprErrorKind::TooLong });
        }
        let mut reader = Reader::default();
        // Whether an operator is due, an operand having been read.
        let mut after_operand = false;
        let mut iter = tokens(text)?.into_iter().peekable();
        while let Some((token, at)) = iter.next() {
            after_operand = if after_operand {
                reader.operator(token, at)?
            } else {
                let opens = matches!(token, Token::Word(_))
                    && matches!(iter.peek(), Some((Token::Open, _)));
                if opens {
                    iter.next();
                }
                reader.operand(token, at, opens)?
            };
        }
        if !after_operand {
            return Err(ExprError { at: text.len(), kind: ExprErrorKind::Unexpected });
        }
        let Reader { mut program, mut stack, .. } = reader;
        unwind(&mut stack, &mut program, 0);
        if let Some(Pending::Open(at, _)) = stack.last() {
            return Err(ExprError { at: *at, kind: ExprErrorKind::Unbalanced });
        }
        Ok(Self { text: text.to_owned(), program })
    }

    /// The names it refers to, in the order they are read, each once.
    #[must_use]
    pub fn names(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for (op, _) in &self.program {
            if let Op::Name(name) = op
                && !out.contains(&name.as_str())
            {
                out.push(name);
            }
        }
        out
    }

    /// Its value and its tangent, each name's given by `value`, by forward
    /// differentiation: a min or max takes the operand that `evaluate` does, the second on a
    /// tie of values only when its tangent is the larger (max) or smaller (min). What has no
    /// tangent carries none, however steep a function is at its value; one that moves where a
    /// function is infinitely steep, a square root's at 0, has a tangent not finite.
    ///
    /// # Errors
    ///
    /// Those of [`Expression::evaluate`].
    pub fn tangent(
        &self,
        value: impl Fn(&str) -> Option<(f64, f64)>,
    ) -> Result<(f64, f64), ExprError> {
        let mut stack: Vec<(f64, f64)> = Vec::new();
        let malformed = |at| ExprError { at, kind: ExprErrorKind::Unexpected };
        for (op, at) in &self.program {
            let at = *at;
            let mut pop = || stack.pop().ok_or_else(|| malformed(at));
            let v = match op {
                Op::Number(n) => (*n, 0.0),
                Op::Pi => (core::f64::consts::PI, 0.0),
                Op::Name(name) => value(name).ok_or_else(|| ExprError {
                    at,
                    kind: ExprErrorKind::UnknownName(name.clone()),
                })?,
                Op::Negate => {
                    let (a, da) = pop()?;
                    (-a, -da)
                }
                Op::Binary(binary) => {
                    let ((b, db), (a, da)) = (pop()?, pop()?);
                    match binary {
                        Binary::Add => (a + b, da + db),
                        Binary::Subtract => (a - b, da - db),
                        Binary::Multiply => (a * b, along(da, b) + along(db, a)),
                        Binary::Divide => {
                            // By the divisor itself, its square leaving the range of f64.
                            let part = |d: f64| if d == 0.0 { 0.0 } else { d / b };
                            (a / b, part(da) - along(part(db), a / b))
                        }
                    }
                }
                Op::Call(function) => {
                    if function.arity() == 2 {
                        let ((b, db), (a, da)) = (pop()?, pop()?);
                        function.tangent2((a, da), (b, db))
                    } else {
                        function.tangent1(pop()?)
                    }
                }
            };
            stack.push(v);
        }
        let result = stack.pop().filter(|_| stack.is_empty()).ok_or_else(|| malformed(0))?;
        if result.0.is_finite() {
            Ok(result)
        } else {
            Err(ExprError { at: 0, kind: ExprErrorKind::NotFinite })
        }
    }

    /// Its value, each name's value given by `value`.
    ///
    /// # Errors
    ///
    /// [`ExprErrorKind::UnknownName`] for a name `value` gives nothing for, and
    /// [`ExprErrorKind::NotFinite`] if the value is neither finite nor a number.
    pub fn evaluate(&self, value: impl Fn(&str) -> Option<f64>) -> Result<f64, ExprError> {
        let mut stack: Vec<f64> = Vec::new();
        let malformed = |at| ExprError { at, kind: ExprErrorKind::Unexpected };
        for (op, at) in &self.program {
            let at = *at;
            let mut pop = || stack.pop().ok_or_else(|| malformed(at));
            let v = match op {
                Op::Number(n) => *n,
                Op::Pi => core::f64::consts::PI,
                Op::Name(name) => value(name).ok_or_else(|| ExprError {
                    at,
                    kind: ExprErrorKind::UnknownName(name.clone()),
                })?,
                Op::Negate => -pop()?,
                Op::Binary(binary) => {
                    let (b, a) = (pop()?, pop()?);
                    match binary {
                        Binary::Add => a + b,
                        Binary::Subtract => a - b,
                        Binary::Multiply => a * b,
                        Binary::Divide => a / b,
                    }
                }
                Op::Call(function) => {
                    if function.arity() == 2 {
                        let (b, a) = (pop()?, pop()?);
                        function.apply(a, b)
                    } else {
                        function.apply(pop()?, 0.0)
                    }
                }
            };
            stack.push(v);
        }
        let result = stack.pop().filter(|_| stack.is_empty()).ok_or_else(|| malformed(0))?;
        if result.is_finite() {
            Ok(result)
        } else {
            Err(ExprError { at: 0, kind: ExprErrorKind::NotFinite })
        }
    }
}

/// Moves pending operators of at least `precedence` to the program, down to the nearest
/// opening parenthesis: every binary operator is left-associative.
fn unwind(stack: &mut Vec<Pending>, program: &mut Vec<(Op, usize)>, precedence: u8) {
    while let Some(top) = stack.last() {
        let (op, at) = match top {
            Pending::Negate(at) if NEGATE >= precedence => (Op::Negate, *at),
            Pending::Binary(binary, at) if binary.precedence() >= precedence => {
                (Op::Binary(*binary), *at)
            }
            Pending::Negate(_) | Pending::Binary(..) | Pending::Open(..) => return,
        };
        stack.pop();
        program.push((op, at));
    }
}

/// The text's tokens, each with the byte where it starts.
fn tokens(text: &str) -> Result<Vec<(Token, usize)>, ExprError> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let token = match c {
            ' ' | '\t' | '\n' | '\r' => continue,
            '+' => Token::Binary(Binary::Add),
            '-' => Token::Binary(Binary::Subtract),
            '*' => Token::Binary(Binary::Multiply),
            '/' => Token::Binary(Binary::Divide),
            '(' => Token::Open,
            ')' => Token::Close,
            ',' => Token::Comma,
            '0'..='9' => {
                // Digits, a point, an exponent and its sign: the span `f64`'s parser judges.
                let mut end = at + 1;
                let mut last = c;
                while let Some((i, d)) = chars.peek().copied() {
                    let sign = matches!(d, '+' | '-') && matches!(last, 'e' | 'E');
                    if !(d.is_ascii_digit() || matches!(d, '.' | 'e' | 'E') || sign) {
                        break;
                    }
                    chars.next();
                    (end, last) = (i + 1, d);
                }
                let unexpected = ExprError { at, kind: ExprErrorKind::Unexpected };
                let n: f64 = text.get(at..end).and_then(|s| s.parse().ok()).ok_or(unexpected)?;
                if !n.is_finite() {
                    return Err(ExprError { at, kind: ExprErrorKind::NotFinite });
                }
                Token::Number(n)
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut word = String::from(c);
                while let Some((_, d)) = chars.peek().copied() {
                    if !(d.is_ascii_alphanumeric() || d == '_') {
                        break;
                    }
                    chars.next();
                    word.push(d);
                }
                Token::Word(word)
            }
            _ => return Err(ExprError { at, kind: ExprErrorKind::Unexpected }),
        };
        out.push((token, at));
        if out.len() > MAX_TOKENS {
            return Err(ExprError { at, kind: ExprErrorKind::TooLong });
        }
    }
    Ok(out)
}

impl fmt::Display for Expression {
    /// The text it was read from, as it was: written so, it reads back within the limits it
    /// was read within, to the same program.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
