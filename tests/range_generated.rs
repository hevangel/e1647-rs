//! GEN-09: reduced-set algebra over range-generated fields, exact
//! enumeration for other single-field shapes, and the E0317 boundaries.

fn run(members: &str, action: &str) -> (String, Vec<String>) {
    let source = format!(
        "struct s {{ {members} }};\n\
         extend sys {{ run() is also {{ var v: s; gen v; {action} }}; }};"
    );
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    let codes = result
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    (result.output, codes)
}

/// The reduced set of `~a: uint(bits: 4)` under `constraints` is exactly
/// the values for which the constraints hold.
fn assert_set_is_exact(constraints: &str, holds: impl Fn(u32) -> bool) {
    let members = format!("~a: uint(bits: 4); b: uint; keep b == 5; {constraints}");
    let probe: String = (0..16)
        .map(|value| format!("out({value} in rgf_get_range(v.a), \" \");"))
        .collect();
    let (output, codes) = run(&members, &probe);
    assert!(codes.is_empty(), "{constraints}: {codes:?}");
    let got: Vec<&str> = output.split_whitespace().collect();
    let expected: Vec<&str> = (0..16)
        .map(|value| if holds(value) { "TRUE" } else { "FALSE" })
        .collect();
    assert_eq!(got, expected, "{constraints}");
}

#[test]
fn negation_implication_and_split_conjunctions_reduce_exactly() {
    assert_set_is_exact("keep !(a > 3);", |a| a <= 3);
    assert_set_is_exact("keep not (a < 3 || a > 9);", |a| (3..=9).contains(&a));
    assert_set_is_exact("keep a > 3 => a > 9;", |a| !(a > 3) || a > 9);
    assert_set_is_exact("keep b == 5 => (a > 3 && a != 7);", |a| a > 3 && a != 7);
}

#[test]
fn arithmetic_over_a_small_field_is_enumerated() {
    assert_set_is_exact("keep a % 3 == 1;", |a| a % 3 == 1);
    assert_set_is_exact("keep a * a < b * 10;", |a| a * a < 50);
    assert_set_is_exact("keep a + 1 < b or a == 12;", |a| a + 1 < 5 || a == 12);
    assert_set_is_exact("keep 10 / a == 2;", |a| a == 4 || a == 5);
}

#[test]
fn a_conjunction_over_two_fields_reduces_each() {
    let (output, codes) = run(
        "~a: uint; ~c: uint; b: uint; keep a > 3 && c < 10 && b == 5;",
        "out(v.a, \" \", 9 in rgf_get_range(v.c), \" \", v.b);",
    );
    assert!(codes.is_empty(), "{codes:?}");
    assert_eq!(output.trim(), "4 TRUE 5");
}

#[test]
fn unsupported_shapes_say_why() {
    for (constraint, reason) in [
        ("keep a < c;", "relates two range-generated fields"),
        (
            "keep a > 3 || c < 10;",
            "relates two range-generated fields",
        ),
        ("keep a + 1 < 5;", "at most 65536 values"),
        ("keep (a & 1) == 1;", "bitwise operators"),
    ] {
        let (_, codes) = run(&format!("~a: uint; ~c: uint; {constraint}"), "");
        assert!(
            codes.len() == 1 && codes[0].starts_with("E0317") && codes[0].contains(reason),
            "{constraint}: {codes:?}"
        );
    }
}

#[test]
fn an_empty_enumerated_set_reports_no_solution() {
    let (_, codes) = run("~a: uint(bits: 4); keep a * 2 == 7;", "");
    assert!(
        codes.len() == 1 && codes[0].starts_with("E0407"),
        "{codes:?}"
    );
}
