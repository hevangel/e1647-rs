//! GEN-02: `all_different` as a generation constraint, and wide problems
//! that rejection sampling cannot hit. Every generated value is checked by
//! the program itself, so the interpreter's semantics decide correctness.

fn run(source: &str, seed: u64) -> (String, Vec<&'static str>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, seed);
    let codes = result.diagnostics.iter().map(|d| d.code).collect();
    (result.output, codes)
}

fn program(members: &str, action: &str) -> String {
    format!(
        "struct s {{ {members} }};\n\
         extend sys {{ run() is also {{ var v: s; gen v; {action} }}; }};"
    )
}

fn assert_holds(members: &str, predicate: &str) {
    let source = program(members, &format!("out({predicate});"));
    for seed in 0..8 {
        let (output, codes) = run(&source, seed);
        assert!(codes.is_empty(), "{members} seed {seed}: {codes:?}");
        assert_eq!(output.trim(), "TRUE", "{members} seed {seed}");
    }
}

fn assert_no_solution(members: &str) {
    let (output, codes) = run(&program(members, "out(\"generated\");"), 1);
    assert_eq!(output, "", "{members}");
    assert_eq!(codes, ["E0407"], "{members}");
}

#[test]
fn all_different_over_scalar_fields_uses_the_whole_domain() {
    assert_holds(
        "a: uint(bits: 2); b: uint(bits: 2); c: uint(bits: 2); d: uint(bits: 2); \
         keep {a; b; c; d}.all_different(it);",
        "v.a != v.b and v.a != v.c and v.a != v.d and v.b != v.c and v.b != v.d and v.c != v.d",
    );
    assert_holds(
        "a: int(bits: 3); b: int(bits: 3); keep {a; b; 0; 1}.all_different(it); keep a < b;",
        "v.a < v.b and v.a != 0 and v.a != 1 and v.b != 0 and v.b != 1",
    );
}

#[test]
fn all_different_over_a_list_draws_distinct_items() {
    assert_holds(
        "l: list of uint(bits: 3); keep l.size() == 8; keep l.all_different(it);",
        "v.l.size() == 8 and v.l.all_different(it)",
    );
    assert_holds(
        "l: list of byte; keep l.size() == 200; keep l.all_different(it);",
        "v.l.size() == 200 and v.l.all_different(it)",
    );
}

#[test]
fn impossible_all_different_reports_no_solution() {
    assert_no_solution("a: bit; b: bit; c: bit; keep {a; b; c}.all_different(it);");
    assert_no_solution("l: list of bit; keep l.size() == 3; keep l.all_different(it);");
}

#[test]
fn wide_linear_problems_solve_with_checked_candidates() {
    assert_holds("a: uint; b: uint; keep a + b == 5000;", "v.a + v.b == 5000");
    assert_holds(
        "a: int; b: int; keep a + b == 10; keep a >= 0; keep b >= 0;",
        "v.a + v.b == 10 and v.a >= 0 and v.b >= 0",
    );
}

#[test]
fn wide_problems_beyond_the_search_budget_keep_their_semantics() {
    // Neither sampling nor the bounded search finds factors of a number in
    // a 32-bit domain; the failure is reported, not papered over.
    assert_no_solution("a: uint; b: uint; keep a * b == 1000003; keep a > 1; keep b > 1;");
}

#[test]
fn an_unknown_receiver_of_all_different_is_diagnosed() {
    let parsed = e1647::parser::parse(&program("a: bit; keep {a; zz}.all_different(it);", ""));
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let checked = e1647::check::check_declarations(&parsed.declarations);
    assert!(
        elaborated
            .diagnostics
            .iter()
            .chain(&checked)
            .any(|d| d.code == "E0204")
    );
}

#[test]
fn list_sums_are_hit_exactly_and_within_bounds() {
    assert_holds(
        "l: list of byte; keep l.size() == 6; keep l.sum(it) == 700;",
        "v.l.size() == 6 and v.l.sum(it) == 700",
    );
    assert_holds(
        "l: list of int; keep l.size() in [3..5]; keep -10000 == l.sum(it);",
        "v.l.size() >= 3 and v.l.size() <= 5 and v.l.sum(it) == -10000",
    );
    assert_holds(
        "l: list of uint; keep l.size() == 10; keep l.sum(it) <= 100; keep 90 < l.sum(it);",
        "v.l.sum(it) > 90 and v.l.sum(it) <= 100",
    );
}

#[test]
fn an_unreachable_list_sum_reports_no_solution() {
    assert_no_solution("l: list of bit; keep l.size() == 3; keep l.sum(it) == 4;");
    assert_no_solution("l: list of byte; keep l.sum(it) > 5; keep l.sum(it) < 5;");
}

#[test]
fn a_permutation_of_constants_is_generated() {
    assert_holds(
        "l: list of uint; keep l.is_a_permutation({10; 20; 30; 40; 50; 60; 70; 80; 80});",
        "v.l.size() == 9 and v.l.is_a_permutation({10; 20; 30; 40; 50; 60; 70; 80; 80})",
    );
    // An item the element type cannot hold is never generated.
    assert_no_solution("l: list of uint(bits: 2); keep l.is_a_permutation({1; 7});");
    assert_no_solution("l: list of uint; keep l.size() == 3; keep l.is_a_permutation({1; 2});");
}

#[test]
fn an_unknown_name_in_a_sum_key_is_diagnosed() {
    let parsed = e1647::parser::parse(&program("l: list of byte; keep l.sum(it + zz) == 3;", ""));
    let checked = e1647::check::check_declarations(&parsed.declarations);
    assert!(checked.iter().any(|d| d.code == "E0204"));
}
