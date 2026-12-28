//! STD-01: TLM is an explicit exclusion, reported as `E0744`.

use e1647::parser::parse;

fn codes(member: &str) -> Vec<&'static str> {
    let source = format!("<'\nunit u {{\n    {member}\n    ok: int;\n}};\n'>\n");
    parse(&source)
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

#[test]
fn tlm_port_and_socket_declarations_are_reported() {
    for member in [
        "p: out interface_port of tlm_analysis of int is instance;",
        "p: in interface_port of tlm_put of int using prefix=a_ is instance;",
        "p: interface_port of tlm_analysis of int is instance;",
        "p: list of out interface_port of tlm_analysis of int is instance;",
        "s: tlm_initiator_socket of payload is instance;",
        "s: tlm_target_socket of payload using prefix=a_ is instance;",
    ] {
        assert_eq!(codes(member), ["E0744"], "{member}");
    }
}

#[test]
fn similar_names_are_not_excluded() {
    for member in [
        "interface_port: int;",
        "p: out simple_port of int is instance;",
    ] {
        assert!(codes(member).is_empty(), "{member}");
    }
}
