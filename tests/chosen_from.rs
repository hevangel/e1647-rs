//! GEN-08: a `chosen_from` target is solved together with its co-constraints,
//! including comparisons of the target as a whole object.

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
        "struct pkt {{ v: uint(bits: 16); }};\n\
         struct holder {{ !l: list of pkt; {members} }};\n\
         extend sys {{ run() is also {{\n\
           var h: holder = new;\n\
           var i: int;\n\
           for i from 1 to 5 {{ var e: pkt = new; e.v = i * 1000; h.l.add(e); }};\n\
           {action}\n\
         }}; }};"
    )
}

fn assert_holds(members: &str, action: &str, predicate: &str) {
    let source = program(members, &format!("{action} out({predicate});"));
    for seed in 0..8 {
        let (output, codes) = run(&source, seed);
        assert!(codes.is_empty(), "{members} seed {seed}: {codes:?}");
        assert_eq!(output.trim(), "TRUE", "{members} seed {seed}");
    }
}

// Filtering after sampling `x` would report E0417 almost every time.
#[test]
fn the_target_and_other_fields_are_solved_together() {
    assert_holds(
        "p: pkt; x: uint(bits: 16); y: uint(bits: 16);\n\
         keep p chosen_from read_only(l); keep x == p.v + 7; keep x + y == 9000;",
        "gen h;",
        "h.x == h.p.v + 7 and h.x + h.y == 9000 and h.l.has(it == h.p)",
    );
}

#[test]
fn another_field_can_equal_the_target() {
    assert_holds(
        "p: pkt; q: pkt; keep p chosen_from read_only(l); keep q == p; keep p.v > 3500;",
        "gen h;",
        "h.q == h.p and h.p.v > 3500",
    );
    assert_holds(
        "p: pkt; q: pkt; keep p chosen_from read_only(l);\n\
         keep q chosen_from read_only(l); keep p != q; keep p.v + q.v == 9000;",
        "gen h;",
        "h.p != h.q and h.p.v + h.q.v == 9000",
    );
}

#[test]
fn whole_object_comparisons_filter_an_explicitly_generated_target() {
    assert_holds(
        "p: pkt; q: pkt; keep p chosen_from read_only(l); keep p == q;",
        "h.q = h.l[2]; gen h.p;",
        "h.p == h.l[2]",
    );
    assert_holds(
        "p: pkt; !q: pkt; keep p chosen_from read_only(l); keep p != q;\n\
         keep p.v < 2500;",
        "h.q = h.l[0]; gen h;",
        "h.p == h.l[1]",
    );
}

#[test]
fn an_impossible_choice_reports_no_element() {
    for members in [
        "p: pkt; !q: pkt; keep p chosen_from read_only(l); keep p == q;",
        "p: pkt; x: uint(bits: 4); keep p chosen_from read_only(l); keep x == p.v;",
    ] {
        let (output, codes) = run(&program(members, "gen h; out(\"generated\");"), 1);
        assert_eq!(output, "", "{members}");
        assert_eq!(codes, ["E0417"], "{members}");
    }
}
