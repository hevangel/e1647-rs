//! GEN-01 differential tests: the solver's constraint IR must agree with
//! the interpreter's integer evaluation. Each predicate is evaluated by the
//! interpreter over the whole (small) domain; when the translation accepts
//! it, the enumeration solver must produce exactly the same solution set.
//! Shapes the IR cannot express must be declined, never mistranslated.

use e1647::ast::{DeclarationKind, Expr, Member};
use e1647::solve::{SolveOutcome, Solver, SolverBackend, translate};
use std::collections::{BTreeMap, BTreeSet};

fn parse_exprs(source: &str) -> Vec<Expr> {
    let wrapped = format!("struct s {{}};\nextend s {{ keep {source}; }};\n");
    let parsed = e1647::parser::parse(&wrapped);
    assert!(
        parsed.diagnostics.is_empty(),
        "{source}: {:?}",
        parsed.diagnostics
    );
    parsed
        .declarations
        .iter()
        .find(|d| d.name == "s" && d.kind == DeclarationKind::Extend)
        .expect("extend s")
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constraint(constraint) => Some(constraint.expr.clone()),
            _ => None,
        })
        .collect()
}

/// Variable declarations: name, e type text, inclusive bounds.
type Vars<'a> = &'a [(&'a str, &'a str, (i64, i64))];

/// Every assignment the interpreter accepts for `predicate`.
fn interpreter_solutions(predicate: &str, vars: Vars) -> BTreeSet<Vec<i128>> {
    let mut body = String::new();
    for (name, ty, _) in vars {
        body.push_str(&format!("var {name}: {ty};\n"));
    }
    let mut inner = String::new();
    let names: Vec<_> = vars.iter().map(|(name, _, _)| *name).collect();
    let print = names
        .iter()
        .map(|name| format!("{name}, \" \""))
        .collect::<Vec<_>>()
        .join(", ");
    inner.push_str(&format!("if {predicate} {{ out({print}, \"\\n\"); }};"));
    for (name, _, (lo, hi)) in vars.iter().rev() {
        inner = format!("for v_{name} from {lo} to {hi} {{ {name} = v_{name}; {inner} }};");
    }
    let source = format!("extend sys {{ run() is also {{ {body} {inner} }}; }};");
    let parsed = e1647::parser::parse(&source);
    assert!(
        parsed.diagnostics.is_empty(),
        "{predicate}: {:?}",
        parsed.diagnostics
    );
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{predicate}: {:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 0);
    assert!(
        result.diagnostics.is_empty(),
        "{predicate}: {:?}",
        result.diagnostics
    );
    result
        .output
        .lines()
        .map(|line| {
            line.split_whitespace()
                .map(|field| field.parse::<i128>().unwrap())
                .collect()
        })
        .collect()
}

/// Every assignment the solver produces over enough seeds.
fn solver_solutions(
    problem: &e1647::solve::Problem,
    expected: usize,
    predicate: &str,
) -> BTreeSet<Vec<i128>> {
    let mut found = BTreeSet::new();
    if expected == 0 {
        assert_eq!(
            Solver::Enumerate.solve(problem, 0),
            SolveOutcome::Unsat,
            "{predicate}"
        );
        return found;
    }
    for seed in 0..(expected as u64 * 2 + 4) {
        match Solver::Enumerate.solve(problem, seed) {
            SolveOutcome::Solved(values) => {
                found.insert(values);
            }
            other => panic!("{predicate}: seed {seed} gave {other:?}"),
        }
    }
    found
}

/// Returns whether the predicate was translated (true) or declined.
fn check(predicate: &str, vars: Vars) -> bool {
    let bounds: BTreeMap<String, (i64, i64)> = vars
        .iter()
        .map(|(name, _, bounds)| (name.to_string(), *bounds))
        .collect();
    let Ok(problem) = translate(&parse_exprs(predicate), &bounds) else {
        return false;
    };
    let expected = interpreter_solutions(predicate, vars);
    let actual = solver_solutions(&problem, expected.len(), predicate);
    assert_eq!(actual, expected, "{predicate}");
    true
}

const MIXED: Vars = &[
    ("a", "uint(bits: 3)", (0, 7)),
    ("b", "int(bits: 3)", (-4, 3)),
    ("c", "int(bits: 2)", (-2, 1)),
];

#[test]
fn mixed_width_and_signedness_comparisons_agree() {
    // Shapes whose operands and intermediates stay non-negative, or that
    // involve no unsigned field, mean the same thing in both engines.
    for predicate in [
        "b == c",
        "b < c",
        "b - c >= 3",
        "b + c == 4",
        "c * 4 == b",
        "-b == c",
        "b != c && c != 0",
        "a == 7",
        "a > 3 && a < 9",
        "a + 2 == 9",
        "a * 2 == 14",
        "a in [2 .. 5] && b not in [-1, 0, 1]",
        "a >= 2 || b < c",
        // Equality against a non-negative side: a negative operand wraps
        // to at least 2^31 in the interpreter and is unequal in the IR.
        "a == b",
        "a != b",
        // Ring-only equality is safe even when a side can be negative:
        // both sides compare modulo 2^32 and their true difference stays
        // inside (-2^32, 2^32).
        "a + b == c",
        "a + b != c",
        "a * 2 - b * 3 == c",
        "a - b * c == 3",
        "-a == b",
        "a - 7 == b",
    ] {
        assert!(check(predicate, MIXED), "{predicate} must translate");
    }
}

#[test]
fn negative_values_beside_unsigned_fields_are_declined() {
    // 5.6.3 rule (a): an operation with an unsigned operand computes as
    // unsigned 32-bit, so `a < b` with a negative `b` compares against
    // 2^32 + b. The mathematical IR would disagree (a=0, b=-4 satisfies
    // the interpreter's `a < b` but not the IR's), hence the fallback.
    for predicate in [
        "a < b",
        "a > b + c",
        "a - b >= c",
        "b - a < -3",
        "a - 7 < 0",
        "a - 1 < 3",
        "a > -1",
        "a >= c || b < c",
        "a * 2 - b * 3 < c",
        "a - 1 in [0 .. 3]",
        // Division is not a ring operation: a wrapped numerator changes
        // the quotient even under equality.
        "(a - 3) / 2 == b",
        // The negated side has no unsigned operand, so it stays signed.
        "-b == a",
        "a + b == b + 1",
        "(a + b) % 3 == c",
    ] {
        assert!(!check(predicate, MIXED), "{predicate} must fall back");
    }
}

#[test]
fn interpreter_semantics_that_motivate_the_unsigned_fallback() {
    // Pins the interpreter side of the contract: if these change, the
    // unsigned-context analysis in `solve::translate` must be revisited.
    let mixed = interpreter_solutions("a < b", MIXED);
    assert!(mixed.contains(&vec![0, -4, 0]));
    let wrapped = interpreter_solutions(
        "a - b < 0",
        &[
            ("a", "uint(bits: 4)", (0, 15)),
            ("b", "uint(bits: 4)", (0, 15)),
        ],
    );
    assert!(wrapped.is_empty());
}

#[test]
fn unsigned_subtraction_does_not_wrap_in_either_engine() {
    // Non-negative intermediates: both engines agree. Subtractions that
    // can go negative are declined (see the previous tests).
    let vars: Vars = &[
        ("a", "uint(bits: 4)", (0, 15)),
        ("b", "uint(bits: 4)", (0, 15)),
    ];
    assert!(check("a + b == 30", vars));
    assert!(check("a * b == 225", vars));
    assert!(check("a * b + a == 240", vars));
    assert!(check("a - b == 15", vars));
    assert!(check("a - b != 3", vars));
    assert!(!check("a - b < 0", vars));
    assert!(!check("b - a > 14", vars));
}

#[test]
fn division_and_modulo_truncate_toward_zero_in_both_engines() {
    let vars: Vars = &[
        ("a", "int(bits: 6)", (-32, 31)),
        ("b", "int(bits: 3)", (-4, 3)),
    ];
    let mut translated = 0;
    for predicate in [
        "a / 3 == -4",
        "a / -3 == 2",
        "a % 5 == -2",
        "a % -5 == 3",
        "a % 4 < 0",
        "a / 4 >= 2",
        "a / 3 < b",
        "a % 7 == b",
        "a / 3 == b && a % 3 == 0",
    ] {
        translated += usize::from(check(predicate, vars));
    }
    assert!(
        translated >= 6,
        "only {translated} division shapes translated"
    );
}

#[test]
fn shifts_bitwise_and_slices_are_declined_not_mistranslated() {
    let vars: Vars = &[
        ("a", "uint(bits: 4)", (0, 15)),
        ("b", "int(bits: 4)", (-8, 7)),
    ];
    for predicate in [
        "a << 1 == 6",
        "a >> 1 == 3",
        "b >> 1 == -2",
        "(a & 3) == 1",
        "(a | b) == 5",
        "(a ^ b) == 1",
        "~a == 3",
        "a[1:0] == 2",
    ] {
        assert!(!check(predicate, vars), "{predicate} must fall back");
    }
}

#[test]
fn small_fields_of_every_base_agree() {
    let vars: Vars = &[
        ("x", "bit", (0, 1)),
        ("y", "nibble", (0, 15)),
        ("z", "int(bits: 2)", (-2, 1)),
    ];
    for predicate in [
        "x + y == 16",
        "x * y == 15",
        "y % 4 == 3 && z < 0",
        "y / 4 == 3 && x == 1",
    ] {
        assert!(check(predicate, vars), "{predicate}");
    }
    // `z` is signed but meets unsigned `y`: ring equality is safe, a
    // negative literal is not wrapped by the interpreter.
    assert!(check("y - z == 17", vars));
    assert!(!check("z - y == -17", vars));
}

#[test]
fn wrapped_32_bit_arithmetic_is_never_solved_mathematically() {
    // These overflow the interpreter's 32-bit intermediate range, so the
    // precision-safety analysis must route them away from the IR solver.
    // Generated values are checked against the interpreter's own keep
    // evaluation over a seed sweep.
    for seed in 0..24 {
        let source = r#"
struct big {
    a: int(bits: 31);
    b: int(bits: 31);
    keep a > 1073741000;
    keep b > 1073741000;
    keep a + b < 0;
};
extend sys {
    run() is also {
        var s: big;
        gen s;
        out(s.a, " ", s.b, "\n");
    };
};"#;
        let parsed = e1647::parser::parse(source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let result = e1647::interp::run(&elaborated, seed);
        // Either generation succeeds with values the interpreter's own
        // wrapped evaluation accepts, or it reports a diagnostic. It must
        // never silently emit values violating the constraint.
        let Some(line) = result.output.lines().next() else {
            assert!(
                !result.diagnostics.is_empty(),
                "seed {seed}: no output, no diagnostic"
            );
            continue;
        };
        let values: Vec<i64> = line
            .split_whitespace()
            .map(|field| field.parse().unwrap())
            .collect();
        assert!(
            values[0] > 1_073_741_000 && values[1] > 1_073_741_000,
            "seed {seed}: {line}"
        );
        let wrapped = (values[0] as i32).wrapping_add(values[1] as i32);
        let mathematical = values[0] + values[1];
        // The solver's mathematical sum would be positive, so a value
        // satisfying `a + b < 0` can only come from the interpreter's
        // evaluation of the actual expression.
        assert!(
            wrapped < 0 || mathematical < 0,
            "seed {seed}: {line} violates keep a + b < 0"
        );
    }
}

#[test]
fn generated_values_satisfy_the_interpreters_unsigned_comparison() {
    // `a < b` with unsigned `a` and signed `b` is evaluated unsigned by
    // the interpreter, so a negative `b` is a valid (large) value. The
    // generator must never return a pair the interpreter rejects.
    let source = r#"
struct pair {
    a: uint(bits: 4);
    b: int(bits: 4);
    keep a < b;
};
extend sys {
    run() is also {
        var p: pair;
        gen p;
        out(p.a < p.b, "\n");
    };
};"#;
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    for seed in 0..32 {
        let result = e1647::interp::run(&elaborated, seed);
        assert!(
            result.diagnostics.is_empty(),
            "seed {seed}: {:?}",
            result.diagnostics
        );
        assert_eq!(result.output.trim(), "TRUE", "seed {seed}");
    }
}

#[test]
fn generated_predicate_sweep_agrees_or_falls_back() {
    // Every combination of a left operand shape, comparison and right
    // operand over mixed-signedness fields: whatever the translation
    // accepts must have exactly the interpreter's solution set.
    let vars: Vars = &[
        ("a", "uint(bits: 2)", (0, 3)),
        ("b", "int(bits: 3)", (-4, 3)),
        ("c", "int(bits: 2)", (-2, 1)),
    ];
    let lefts = [
        "a",
        "b",
        "a + b",
        "a - c",
        "b - c",
        "a * 2",
        "-b",
        "b / 3",
        "b % 3",
        "a % 2",
        "b * c",
        "a + b * 2",
    ];
    let rights = ["a", "c", "0", "2", "-1", "b + 1"];
    let mut translated = 0;
    let mut declined = 0;
    for left in lefts {
        for op in ["==", "!=", "<", "<=", ">", ">="] {
            for right in rights {
                let predicate = format!("{left} {op} {right}");
                if check(&predicate, vars) {
                    translated += 1;
                } else {
                    declined += 1;
                }
            }
        }
    }
    assert!(translated >= 100, "only {translated} translated");
    assert!(declined >= 20, "only {declined} declined");
}

#[test]
fn byte_is_unsigned_in_both_engines() {
    // GEN-25: the solver bounds `byte` to 0..255 and the interpreter's
    // operand class is unsigned 8-bit, so a negative-capable `int` beside a
    // `byte` falls back and the rest of the shapes agree.
    let vars: Vars = &[("a", "byte", (0, 255)), ("b", "int(bits: 3)", (-4, 3))];
    for predicate in [
        "a == 200",
        "a > 127",
        "a in [10 .. 20]",
        "a * 2 == 400",
        "a + 5 == 260",
        "a / 7 == 3 && a % 7 == 2",
        "a == b",
        "a != b",
        "b < 0 && a > 250",
        "a + b == 3",
    ] {
        assert!(check(predicate, vars), "{predicate} must translate");
    }
    for predicate in ["a < b", "a - 200 < 0", "a + b > 3", "a > -1", "a + b == -1"] {
        assert!(!check(predicate, vars), "{predicate} must fall back");
    }
    // A byte never holds a negative value in the interpreter.
    let wrapped = interpreter_solutions("a < 0", &[("a", "byte", (0, 255))]);
    assert!(wrapped.is_empty());
    let wrapped = interpreter_solutions("a - 200 < 0", &[("a", "byte", (0, 255))]);
    assert!(wrapped.is_empty(), "byte subtraction wraps unsigned");
}

/// Every backend this build can select, checked point by point: pinning the
/// variables to each domain point must be `Solved` only for points the
/// interpreter accepts and `Unsat` only for points it rejects. Returns the
/// number of definite answers per backend.
fn check_backends_pointwise(predicate: &str, vars: Vars) -> Vec<(Solver, usize)> {
    let bounds: BTreeMap<String, (i64, i64)> = vars
        .iter()
        .map(|(name, _, bounds)| (name.to_string(), *bounds))
        .collect();
    let problem = translate(&parse_exprs(predicate), &bounds).expect(predicate);
    let expected = interpreter_solutions(predicate, vars);
    let mut points = vec![Vec::new()];
    for var in &problem.vars {
        points = points
            .into_iter()
            .flat_map(|point: Vec<i128>| {
                (var.lower..=var.upper).map(move |value| {
                    let mut next = point.clone();
                    next.push(i128::from(value));
                    next
                })
            })
            .collect();
    }
    // The problem orders variables by name; the interpreter by declaration.
    let order: Vec<usize> = vars
        .iter()
        .map(|(name, _, _)| problem.vars.iter().position(|v| &v.name == name).unwrap())
        .collect();
    let backends = [Solver::Auto, Solver::Enumerate, Solver::Pumpkin];
    backends
        .into_iter()
        .map(|backend| {
            let mut definite = 0;
            // Over the declared domains: every answer is a member, and
            // `Unsat` means the interpreter accepts nothing.
            for seed in 0..16 {
                match backend.solve(&problem, seed) {
                    SolveOutcome::Solved(values) => {
                        let declared: Vec<i128> = order.iter().map(|&at| values[at]).collect();
                        assert!(
                            expected.contains(&declared),
                            "{predicate}: {backend:?} chose {values:?}"
                        );
                    }
                    SolveOutcome::Unsat => {
                        assert!(expected.is_empty(), "{predicate}: {backend:?}");
                    }
                    SolveOutcome::Unsupported => {}
                }
            }
            for point in &points {
                let mut pinned = problem.clone();
                for (var, value) in pinned.vars.iter_mut().zip(point) {
                    var.lower = *value as i64;
                    var.upper = *value as i64;
                }
                let declared: Vec<i128> = order.iter().map(|&at| point[at]).collect();
                let member = expected.contains(&declared);
                match backend.solve(&pinned, 7) {
                    SolveOutcome::Solved(values) => {
                        assert!(member, "{predicate}: {backend:?} accepted {point:?}");
                        assert_eq!(&values, point, "{predicate}: {backend:?}");
                        definite += 1;
                    }
                    SolveOutcome::Unsat => {
                        assert!(!member, "{predicate}: {backend:?} rejected {point:?}");
                        definite += 1;
                    }
                    SolveOutcome::Unsupported => {}
                }
            }
            (backend, definite)
        })
        .collect()
}

#[test]
fn every_backend_agrees_with_the_interpreter_point_by_point() {
    let vars: Vars = &[
        ("a", "uint(bits: 3)", (0, 7)),
        ("b", "int(bits: 3)", (-4, 3)),
    ];
    for predicate in [
        "a == b",
        "a != b",
        "a + 2 == 9",
        "a * 2 - b * 3 == a",
        "a in [2 .. 5] && b not in [-1, 0, 1]",
        "a >= 2 || b < -1",
        "a % 4 == 3 || a % 4 == 0",
        "b % 3 == -1",
        "b % 3 != 1",
        "a / 3 >= 1 && b / 2 == -1",
        "a > 2 && b > -3 && a != 5",
        "a == 9",
    ] {
        let results = check_backends_pointwise(predicate, vars);
        // The enumeration backend decides every point. `Auto` and
        // `Pumpkin` need the `solver-pumpkin` feature for linear problems;
        // without it they decline, which is the deliberate fallback.
        for (backend, definite) in results {
            if backend == Solver::Enumerate || cfg!(feature = "solver-pumpkin") {
                assert!(definite > 0, "{predicate}: {backend:?} decided nothing");
            }
        }
    }
}

fn run_source(source: &str, seed: u64) -> (String, Vec<&'static str>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let result = e1647::interp::run(&elaborated, seed);
    let codes = result.diagnostics.iter().map(|d| d.code).collect();
    (result.output, codes)
}

#[test]
fn values_above_the_31_bit_solver_domain_are_not_reported_unsatisfiable() {
    // An unsized `int` is 32 bits wide while its solver domain is 31, so an
    // `Unsat` over that domain is not a verdict.
    for (ty, keep, low) in [
        ("int", "v > 1073741823", 1_073_741_824_i64),
        ("int", "v < -1073741824", i64::from(i32::MIN)),
    ] {
        let source = format!(
            "struct s {{ v: {ty}; keep {keep}; }};\n\
             extend sys {{ run() is also {{ var x: s; gen x; out(x.v); }}; }};"
        );
        for seed in 0..8 {
            let (output, codes) = run_source(&source, seed);
            assert!(codes.is_empty(), "{keep}: {codes:?}");
            let value: i64 = output.trim().parse().unwrap();
            let high = if low < 0 {
                -1_073_741_825
            } else {
                i64::from(i32::MAX)
            };
            assert!((low..=high).contains(&value), "{keep}: {value}");
        }
    }
}

#[test]
fn contradictions_over_the_full_type_range_stay_unsatisfiable() {
    for keep in [
        "v > 5; keep v < 3",
        "(v == 1 || v == 2) && v > 5",
        "v > 1073741823; keep v < 1073741000",
    ] {
        let source = format!(
            "struct s {{ v: int; keep {keep}; }};\n\
             extend sys {{ run() is also {{ var x: s; gen x; out(x.v); }}; }};"
        );
        let (output, codes) = run_source(&source, 1);
        assert_eq!(output, "", "{keep}");
        assert_eq!(codes, ["E0407"], "{keep}");
    }
}

#[test]
fn large_joint_when_views_are_not_reported_unsatisfiable() {
    // Two active `when` views share `x`; the joint solve is far too large
    // to search and its solver domains are narrower than `int`.
    let source = r#"
struct s {
    p: [hi];
    q: [lo];
    x: int;
    when hi'p { keep x > 1073741823; };
    when lo'q { y: int; keep y < x; };
};
extend sys {
    run() is also {
        var v: s;
        gen v;
        out(v.x > 1073741823);
    };
};"#;
    for seed in 0..4 {
        let (output, codes) = run_source(source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert_eq!(output.trim(), "TRUE", "seed {seed}");
    }
}

#[test]
fn when_view_solver_answers_are_checked_against_wrapped_arithmetic() {
    // `x * 100000` wraps at 32 bits; a mathematically chosen positive `x`
    // need not satisfy the constraint.
    let source = r#"
struct s {
    k: [hi];
    x: int;
    when hi'k { keep x * 100000 > 0; };
};
extend sys {
    run() is also {
        var v: s;
        gen v;
        out(v.x * 100000 > 0);
    };
};"#;
    for seed in 0..32 {
        let (output, codes) = run_source(source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert_eq!(output.trim(), "TRUE", "seed {seed}");
    }
}

#[test]
fn general_divisors_agree_point_by_point() {
    // GEN-03: variable and compound divisors, operands of either sign. A
    // zero divisor satisfies neither a comparison nor its negation.
    let vars: Vars = &[
        ("a", "int(bits: 4)", (-8, 7)),
        ("b", "int(bits: 3)", (-4, 3)),
    ];
    let bounds: BTreeMap<String, (i64, i64)> = vars
        .iter()
        .map(|(name, _, bounds)| (name.to_string(), *bounds))
        .collect();
    for predicate in [
        "a / b == 2",
        "a / b != 2",
        "a % b == -1",
        "a % b >= 1",
        "a / (b + 1) < 0",
        "7 / b == a",
        "a / b + a % b == 1",
        "a % (b * 2) == 1",
        "-a / b > 1",
        "(a + b) / 2 == b",
        "a / b / b == 1",
        "not (a / b == 1)",
    ] {
        let problem = translate(&parse_exprs(predicate), &bounds).expect(predicate);
        let mut members = 0;
        for a in -8..=7 {
            for b in -4..=3 {
                // Evaluate each point as a run of its own: a zero divisor
                // is a runtime error outside generation.
                let source = format!(
                    "extend sys {{ run() is also {{ var a: int(bits: 4) = {a}; \
                     var b: int(bits: 3) = {b}; if {predicate} {{ out(\"yes\"); }}; }}; }};"
                );
                let member = run_source(&source, 0).0.trim() == "yes";
                members += usize::from(member);
                let mut pinned = problem.clone();
                for var in &mut pinned.vars {
                    let value = if var.name == "a" { a } else { b };
                    (var.lower, var.upper) = (value, value);
                }
                let outcome = Solver::Enumerate.solve(&pinned, 0);
                assert_eq!(
                    matches!(outcome, SolveOutcome::Solved(_)),
                    member,
                    "{predicate} at ({a}, {b}): {outcome:?}"
                );
            }
        }
        assert!(members > 0, "{predicate} is vacuous");
    }
}

#[test]
fn possibly_zero_divisors_in_disjunctions_are_declined() {
    let bounds = BTreeMap::from([("a".to_string(), (-8, 7)), ("b".to_string(), (-4, 3))]);
    for predicate in [
        "b == 0 || a / b == 2",
        "a / b == 2 || b == 0",
        "not (a / b == 2 && a > 0)",
        "a / 0 == 1",
        "a % (1 - 1) == 1",
    ] {
        let translated = translate(&parse_exprs(predicate), &bounds);
        // `1 - 1` is not folded: the interpreter reports it at run time.
        if predicate == "a % (1 - 1) == 1" {
            continue;
        }
        assert!(translated.is_err(), "{predicate}: {translated:?}");
    }
}

#[test]
fn generation_avoids_zero_divisors_and_reports_constant_ones() {
    let generate = |members: &str| {
        format!(
            "struct s {{ {members} }};\n\
             extend sys {{ run() is also {{ var v: s; gen v; out(v.b != 0); }}; }};"
        )
    };
    for members in [
        "a: uint(bits: 8); b: uint(bits: 3); keep a / b == 7;",
        "a: uint(bits: 8); b: uint(bits: 3); keep a % b == 2;",
        "a: int(bits: 8); b: int(bits: 8); keep a / b == -3; keep a % b == -2;",
        "a: int(bits: 8); b: int(bits: 8); keep a % (b + 1) == -2; keep b != 0;",
        // A disjunction is sampled, and candidates with b == 0 are rejected.
        "a: int(bits: 4); b: int(bits: 3); keep a / b == 1 || a / b == -1;",
    ] {
        for seed in 0..12 {
            let (output, codes) = run_source(&generate(members), seed);
            assert!(codes.is_empty(), "{members} seed {seed}: {codes:?}");
            assert_eq!(output.trim(), "TRUE", "{members} seed {seed}");
        }
    }
    let (output, codes) = run_source(&generate("b: uint(bits: 3); keep b / 0 == 1;"), 1);
    assert_eq!((output.as_str(), codes), ("", vec!["E0403"]));
    // Only a zero divisor would satisfy the other constraint.
    let (output, codes) = run_source(
        &generate("a: uint(bits: 3); b: uint(bits: 3); keep b == 0; keep a / b == 1;"),
        1,
    );
    assert_eq!((output.as_str(), codes), ("", vec!["E0407"]));
}
