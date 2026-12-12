use e1647::{elab::elaborate, interp::run, parser::parse};

#[test]
fn explicit_clocks_gate_waits_sequences_and_invariants() {
    for (source, output) in [
        (
            include_str!("fixtures/temporal-clocks/wait-and-rule.e"),
            "explicit clock passed\n",
        ),
        (
            include_str!("fixtures/temporal-clocks/invariant-failure.e"),
            "1\n",
        ),
    ] {
        let parsed = parse(source);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let elaborated = elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{:?}",
            elaborated.diagnostics
        );
        assert!(e1647::typing::check_types(&elaborated).is_empty());
        let result = run(&elaborated, 1);
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        assert_eq!(result.output, output);
        assert_eq!(result.dut_errors, 0);
    }
}
