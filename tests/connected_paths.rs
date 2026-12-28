//! GEN-04: `gen` of a nested path solves under the constraints of every
//! enclosing instance, including those that read sibling fields.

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

fn assert_all_true(source: &str) {
    for seed in 0..8 {
        let (output, codes) = run(source, seed);
        assert!(codes.is_empty(), "seed {seed}: {codes:?}");
        assert!(
            !output.is_empty() && output.lines().all(|line| line == "TRUE"),
            "seed {seed}: {output}"
        );
    }
}

const LEAF: &str = "struct leaf { v: uint(bits: 6); w: uint(bits: 6); };\n\
                    struct mid { x: leaf; y: leaf; };\n";

#[test]
fn a_deep_path_takes_constraints_from_every_level() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ m: mid; low: uint(bits: 6);\n\
           keep low == 40; keep m.x.v > low; }};\n\
         extend mid {{ keep x.w == 3; }};\n\
         extend leaf {{ keep v < 50; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; var i: int;\n\
           for i from 1 to 5 {{\n\
             gen t.m.x;\n\
             out(t.m.x.v > 40 and t.m.x.v < 50 and t.m.x.w == 3, \"\\n\");\n\
           }};\n\
         }}; }};"
    ));
}

// The relations sit in a `when` view switched on after the objects exist,
// so that only the path generations have to satisfy them.
#[test]
fn sibling_values_constrain_a_generated_path() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ mode: [plain, linked]; keep soft mode == plain;\n\
           p: leaf; q: leaf; m: mid;\n\
           when linked'mode {{\n\
             keep p.v < q.v; keep m.x.v + m.y.v == 30;\n\
           }}; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; t.mode = linked; t.q.v = 9; t.m.y.v = 12;\n\
           var i: int;\n\
           for i from 1 to 5 {{\n\
             gen t.p; out(t.p.v < t.q.v, \"\\n\");\n\
             gen t.m.x; out(t.m.x.v + t.m.y.v == 30, \"\\n\");\n\
           }};\n\
         }}; }};"
    ));
}

#[test]
fn a_method_generating_its_own_field_honours_sibling_constraints() {
    assert_all_true(&format!(
        "{LEAF}struct top {{ mode: [plain, linked]; keep soft mode == plain;\n\
           p: leaf; q: leaf;\n\
           when linked'mode {{ keep p.v < q.v; }};\n\
           again() is {{ var i: int; for i from 1 to 8 {{ gen p; out(p.v < q.v, \"\\n\"); }}; }}; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; t.mode = linked; t.q.v = 5; t.again();\n\
         }}; }};"
    ));
}

#[test]
fn an_unsatisfiable_connected_path_reports_no_solution() {
    for keep in [
        "keep m.x.v < m.y.v; keep m.y.v == 0",
        // The equality binds `m.x` to its sibling, which is not redrawn
        // and does not satisfy the rest.
        "keep m.x == m.y; keep m.x.v > 10",
    ] {
        let source = format!(
            "{LEAF}struct top {{ m: mid; {keep}; }};\n\
             extend sys {{ run() is also {{ var t: top; gen t.m.x; out(\"generated\"); }}; }};"
        );
        let (output, codes) = run(&source, 1);
        assert_eq!(output, "", "{keep}");
        assert_eq!(codes, ["E0407"], "{keep}");
    }
}

#[test]
fn a_path_through_a_scalar_is_still_rejected() {
    let source = format!(
        "{LEAF}struct top {{ m: mid; }};\n\
         extend sys {{ run() is also {{ var t: top; gen t; gen t.m.x.v.z; }}; }};"
    );
    assert_eq!(run(&source, 1).1, ["E0402"]);
}

const WIDE: &str = "struct leaf { v: uint(bits: 16); w: uint(bits: 16); keep w < v; };\n\
                    struct mid { x: leaf; y: leaf; };\n";

fn assert_generated(members: &str, predicate: &str) {
    assert_all_true(&format!(
        "{WIDE}struct top {{ {members} }};\n\
         extend sys {{ run() is also {{ var t: top; gen t; out({predicate}); }}; }};"
    ));
}

// Sampling alone does not hit these: they need one solve over the leaves of
// the sibling objects and their own constraints.
#[test]
fn sibling_objects_are_solved_together() {
    assert_generated(
        "p: leaf; q: leaf; a: uint(bits: 16);\n\
         keep p.v + q.v == 1000; keep q.v > p.v; keep a == p.w + 7;",
        "t.p.v + t.q.v == 1000 and t.q.v > t.p.v and t.a == t.p.w + 7 \
         and t.p.w < t.p.v and t.q.w < t.q.v",
    );
    assert_generated(
        "m: mid; n: mid; keep m.x.v + m.y.v + n.x.v == 70000; keep n.y.w == m.x.w;",
        "t.m.x.v + t.m.y.v + t.n.x.v == 70000 and t.n.y.w == t.m.x.w",
    );
}

#[test]
fn a_whole_object_equality_binds_one_object() {
    assert_generated(
        "p: leaf; q: leaf; keep p == q; keep p.v > 500; keep q.v < 520;",
        "t.p == t.q and t.q.v > 500 and t.q.v < 520",
    );
    assert_generated(
        "m: mid; n: mid; keep m.x == n.y; keep n.y.v == 4000; keep m.y == m.x;",
        "t.m.x == t.n.y and t.m.y == t.m.x and t.m.x.v == 4000",
    );
    assert_generated(
        "p: leaf; q: leaf; keep p != q; keep p.v == q.v;",
        "t.p != t.q and t.p.v == t.q.v",
    );
}

#[test]
fn a_whole_object_equality_takes_an_existing_object() {
    assert_all_true(&format!(
        "{WIDE}struct top {{ !r: leaf; p: leaf; keep p == r; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top = new; var l: leaf = new; l.v = 12; t.r = l; gen t;\n\
           out(t.p == l and t.p.v == 12);\n\
         }}; }};"
    ));
    assert_all_true(&format!(
        "{WIDE}struct top {{ m: mid; keep m.x == m.y; }};\n\
         extend sys {{ run() is also {{\n\
           var t: top; gen t; var kept: leaf = t.m.y; var v: uint = kept.v;\n\
           gen t.m.x; out(t.m.x == kept and t.m.y.v == v);\n\
         }}; }};"
    ));
}

#[test]
fn contradictory_sibling_constraints_report_no_solution() {
    for keeps in [
        "keep p.v + q.v == 10; keep p.v > 20",
        "keep p == q; keep p.v < q.v",
    ] {
        let source = format!(
            "{WIDE}struct top {{ p: leaf; q: leaf; {keeps}; }};\n\
             extend sys {{ run() is also {{ var t: top; gen t; out(\"generated\"); }}; }};"
        );
        let (output, codes) = run(&source, 1);
        assert_eq!(output, "", "{keeps}");
        assert_eq!(codes, ["E0407"], "{keeps}");
    }
}

#[test]
fn when_views_take_part_in_the_connected_set() {
    assert_all_true(&format!(
        "{WIDE}struct one {{ k: [a, b]; p: leaf; q: leaf; x: uint(bits: 16); keep k == a;\n\
           when a'k {{ keep p.v + q.v == 1000; keep x == p.v; }}; }};\n\
         struct two {{ k: [c, d]; j: [e, f]; p: leaf; q: leaf; keep k == c; keep j == e;\n\
           when c'k {{ keep p.v + q.v == 1000; }}; when e'j {{ keep q.v == 77; }}; }};\n\
         extend sys {{ run() is also {{\n\
           var t: one; gen t; out(t.p.v + t.q.v == 1000 and t.x == t.p.v, \"\\n\");\n\
           var u: two; gen u; out(u.p.v + u.q.v == 1000 and u.q.v == 77);\n\
         }}; }};"
    ));
}
