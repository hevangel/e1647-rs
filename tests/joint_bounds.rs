//! GEN-11: larger joint problems over active `when` subtypes solve, or
//! report the documented resource bound they exceed.

fn run(source: &str) -> (String, Vec<(&'static str, String)>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    let diagnostics = result
        .diagnostics
        .iter()
        .map(|d| (d.code, d.message.clone()))
        .collect();
    (result.output, diagnostics)
}

/// Two independently active views coupled through `shared`.
fn program(alpha: &str, large: &str, predicate: &str) -> String {
    format!(
        "type mode_t: [alpha, beta];\n\
         type size_t: [small, large];\n\
         struct packet_s {{\n\
           !mode: mode_t = alpha;\n\
           !size: size_t = large;\n\
           shared: uint(bits: 3);\n\
           when alpha'mode {{ {alpha} }};\n\
           when large'size {{ {large} }};\n\
         }};\n\
         extend sys {{ packet: packet_s; run() is also {{ gen packet; out({predicate}); }}; }};"
    )
}

fn indexed(bits: u32) -> String {
    let size = 1u32 << bits;
    program(
        &format!(
            "pick: uint(bits: {bits}); items: list of uint(bits: 3);\n\
             keep items.size() == {size}; keep pick == {}; keep items[pick] == shared;",
            size - 3
        ),
        "other: uint(bits: 3); keep other == shared; keep shared == 6;",
        &format!(
            "packet.alpha'items[{}] == 6 and packet.shared == 6",
            size - 3
        ),
    )
}

#[test]
fn an_index_over_more_than_eight_slots_is_solved_jointly() {
    for bits in [4, 6] {
        let (output, diagnostics) = run(&indexed(bits));
        assert!(diagnostics.is_empty(), "{bits}: {diagnostics:?}");
        assert_eq!(output.trim(), "TRUE", "{bits}");
    }
}

#[test]
fn an_index_over_more_than_64_slots_reports_the_bound() {
    let (output, diagnostics) = run(&indexed(7));
    // The implicit generation of `sys` reports in the run output and the
    // explicit `gen` as a diagnostic.
    assert!(output.contains("E0980"), "{output}");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].0, "E0980");
    assert!(diagnostics[0].1.contains("at most 64 slots"));
}

fn guarded(count: usize) -> String {
    let mut members = String::from("items: list of uint(bits: 3); keep items.size() == 2;");
    for guard in 0..count {
        members.push_str(&format!(
            "g{guard}: bool; keep g{guard} => items[g{guard} ? 0 : 1] == shared;"
        ));
    }
    program(
        &members,
        "other: uint(bits: 3); keep other == shared;",
        "packet.shared == packet.large'other",
    )
}

#[test]
fn more_than_four_guards_are_split() {
    let (output, diagnostics) = run(&guarded(6));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(output.trim(), "TRUE");
}

#[test]
fn more_than_eight_guards_report_the_bound() {
    let (output, diagnostics) = run(&guarded(10));
    assert!(output.contains("E0980"), "{output}");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].0, "E0980");
    assert!(diagnostics[0].1.contains("at most 8 guards"));
}
