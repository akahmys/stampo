//! The expression language (ADR-0027) against values worked out by hand (TESTING.md T8),
//! its refusals by kind and byte, and reading what it writes: its text, as read.

use std::f64::consts::PI;

use stampo_param::expr::{MAX_DEPTH, MAX_LENGTH};
use stampo_param::{ExprError, ExprErrorKind, Expression};

fn value(text: &str) -> Result<f64, ExprError> {
    Expression::parse(text)?.evaluate(|name| match name {
        "r" => Some(2.0),
        "n" => Some(7.0),
        _ => None,
    })
}

#[test]
fn values_are_as_worked_out_by_hand() -> Result<(), ExprError> {
    let cases: [(&str, f64); 18] = [
        ("1-2-3", -4.0),
        ("8/4/2", 1.0),
        ("2+3*4", 14.0),
        ("2*3+4", 10.0),
        ("-2*-3", 6.0),
        ("-(1+2)", -3.0),
        ("(1+2)*3", 9.0),
        ("2 * pi * r", 4.0 * PI),
        ("360 / n", 360.0 / 7.0),
        ("1.5e2 + 2.5E-1", 150.25),
        ("sqrt(16) + abs(-3)", 7.0),
        ("pow(2, 10)", 1024.0),
        ("min(max(1, 2), 0.5)", 0.5),
        ("atan2(1, -1)", 0.75 * PI),
        ("exp(ln(5))", 5.0),
        ("sin(pi / 2) + cos(0) + tan(0)", 2.0),
        ("asin(1) + acos(1) + atan(1)", 0.75 * PI),
        ("--3", 3.0),
    ];
    for (text, want) in cases {
        let got = value(text)?;
        assert!((got - want).abs() <= 1e-12 * want.abs().max(1.0), "{text}: {got} against {want}");
    }
    Ok(())
}

fn refused(text: &str) -> ExprError {
    match value(text) {
        Ok(v) => panic!("{text:?} gave {v}"),
        Err(e) => e,
    }
}

#[test]
fn each_refusal_names_its_kind_and_byte() {
    let wrong_arity = ExprErrorKind::WrongArity { function: "pow", expected: 2, found: 1 };
    let cases = [
        ("1 +", 3, ExprErrorKind::Unexpected),
        ("1 2", 2, ExprErrorKind::Unexpected),
        ("* 2", 0, ExprErrorKind::Unexpected),
        ("()", 1, ExprErrorKind::Unexpected),
        ("(1 + 2", 0, ExprErrorKind::Unbalanced),
        ("1 + 2)", 5, ExprErrorKind::Unbalanced),
        ("1, 2", 1, ExprErrorKind::Unexpected),
        ("sin", 0, ExprErrorKind::Unexpected),
        ("foo(1)", 0, ExprErrorKind::UnknownFunction("foo".to_owned())),
        ("2 * k", 4, ExprErrorKind::UnknownName("k".to_owned())),
        ("1 + pow(1)", 4, wrong_arity),
        ("sqrt(1, 2)", 0, ExprErrorKind::WrongArity { function: "sqrt", expected: 1, found: 2 }),
        ("1e999", 0, ExprErrorKind::NotFinite),
        ("1 / 0", 0, ExprErrorKind::NotFinite),
        ("sqrt(-1)", 0, ExprErrorKind::NotFinite),
        ("1 $ 2", 2, ExprErrorKind::Unexpected),
        ("1.2.3", 0, ExprErrorKind::Unexpected),
    ];
    for (text, at, kind) in cases {
        assert_eq!(refused(text), ExprError { at, kind }, "{text:?}");
    }
}

#[test]
fn past_the_limits_is_refused_without_overflowing_the_stack() {
    let deep = format!("{}1{}", "(".repeat(10_000), ")".repeat(10_000));
    assert_eq!(refused(&deep).kind, ExprErrorKind::TooLong);
    let nested = format!("{}1{}", "(".repeat(MAX_DEPTH + 1), ")".repeat(MAX_DEPTH + 1));
    assert_eq!(refused(&nested), ExprError { at: MAX_DEPTH, kind: ExprErrorKind::TooDeep });
    let fine = format!("{}1{}", "(".repeat(MAX_DEPTH), ")".repeat(MAX_DEPTH));
    assert!(value(&fine).is_ok());
    let beside = vec!["(1)"; 2 * MAX_DEPTH].join("+");
    assert!(value(&beside).is_ok(), "groups side by side do not nest");
    let long = "1".repeat(MAX_LENGTH + 1);
    assert_eq!(refused(&long).kind, ExprErrorKind::TooLong);
    let many = vec!["1"; 600].join("+");
    assert_eq!(refused(&many).kind, ExprErrorKind::TooLong);
}

/// A deterministic generator of expressions: a linear congruential sequence choosing, at
/// each depth, a number, a name, a negation, a binary operation or a call.
struct Generator(u64);

impl Generator {
    fn next(&mut self, n: u64) -> u64 {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn expression(&mut self, depth: u32) -> String {
        let choice = if depth == 0 { self.next(2) } else { self.next(7) };
        match choice {
            0 => format!("{}", f64::from(u32::try_from(self.next(100_000)).unwrap_or(0)) / 64.0),
            1 => ["r", "n", "pi"][usize::try_from(self.next(3)).unwrap_or(0)].to_owned(),
            2 => format!("-{}", self.expression(depth - 1)),
            3 | 4 => {
                let op = ["+", "-", "*", "/"][usize::try_from(self.next(4)).unwrap_or(0)];
                format!("({} {op} {})", self.expression(depth - 1), self.expression(depth - 1))
            }
            5 => {
                let f = ["sqrt", "abs", "exp", "sin", "cos", "atan"]
                    [usize::try_from(self.next(6)).unwrap_or(0)];
                format!("{f}({})", self.expression(depth - 1))
            }
            _ => {
                let f = ["min", "max", "atan2"][usize::try_from(self.next(3)).unwrap_or(0)];
                format!("{f}({}, {})", self.expression(depth - 1), self.expression(depth - 1))
            }
        }
    }
}

#[test]
fn what_is_written_reads_back_the_same() -> Result<(), ExprError> {
    let mut generator = Generator(0x5eed);
    for _ in 0..2000 {
        let text = generator.expression(5);
        let read = Expression::parse(&text)?;
        let written = read.to_string();
        let again = Expression::parse(&written)?;
        assert_eq!(read, again, "{text} wrote {written}");
        assert_eq!(again.to_string(), written, "{written} is not written the same twice");
    }
    // Chains as long and deep as the limits allow, which full parentheses would nest past
    // them, as the fuzzer found.
    let chain = vec!["1"; 512].join("+");
    let negations = format!("{}0.25", "- ".repeat(500));
    for text in [chain.as_str(), negations.as_str(), "2*r", " 2 * r\n"] {
        let read = Expression::parse(text)?;
        assert_eq!(read.to_string(), text);
        assert_eq!(Expression::parse(&read.to_string())?, read, "{text}");
    }
    assert_eq!(Expression::parse("2*r")?, Expression::parse("2 *  r")?);
    Ok(())
}

#[test]
fn names_are_listed_once_in_order() -> Result<(), ExprError> {
    let e = Expression::parse("r * n + r / blades")?;
    assert_eq!(e.names(), ["r", "n", "blades"]);
    Ok(())
}

/// `parse_expression`'s seeds (TESTING.md T6): each is read, so that the fuzzer starts past
/// refusals.
#[test]
fn every_seed_is_read() -> Result<(), Box<dyn std::error::Error>> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/parse_expression");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        Expression::parse(&std::fs::read_to_string(&path)?)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        count += 1;
    }
    assert_eq!(count, 3, "seeds in {}", dir.display());
    Ok(())
}
