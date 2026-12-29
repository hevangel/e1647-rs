//! TS-02 (first part): the typed form of a program, call-site inference for
//! untyped parameters and the kinds of members declared in subtypes.

use e1647::typing::{Ty, TypedProgram};

fn typed(source: &str) -> (TypedProgram, Vec<&'static str>) {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = parsed.elaborate();
    let codes = e1647::typing::check_types(&elaborated)
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect();
    (e1647::typing::infer_program(&elaborated), codes)
}

#[test]
fn parameter_kinds_travel_through_calls() {
    let (program, codes) = typed(
        "<'
struct s {
    outer(a) is { inner(a); };
    inner(b) is { var t: string = b; };
    run() is { outer(1); outer(2); };
};
'>",
    );
    assert_eq!(program.parameter("outer", 0), Some(&Ty::Int));
    assert_eq!(program.parameter("inner", 0), Some(&Ty::Int));
    assert_eq!(codes, ["E0220"]);
}

/// An untyped parameter may be reused for another kind, as it can at run
/// time, so doing that withdraws the inference.
#[test]
fn a_reassigned_parameter_is_not_inferred() {
    let (program, codes) = typed(
        "<'
struct s {
    reuse(a) is { a = \"text\"; };
    run() is { reuse(1); };
};
'>",
    );
    assert_eq!(program.parameter("reuse", 0), None);
    assert!(codes.is_empty(), "{codes:?}");
}

/// Disagreeing callers, a receiver of unknown type and an uncalled method
/// leave the parameter unknown, so nothing is reported.
#[test]
fn parameters_stay_unknown_without_agreement() {
    let (program, codes) = typed(
        "<'
struct s {
    mixed(a) is { var t: string = a; };
    hidden(b) is { var t: string = b; };
    unused(c) is { var t: string = c; };
    run(l: list of s) is {
        mixed(1);
        mixed(\"one\");
        hidden(1);
        var x := unused;
        x.hidden(\"two\");
    };
};
'>",
    );
    assert_eq!(program.parameter("mixed", 0), None);
    assert_eq!(program.parameter("hidden", 0), None);
    assert_eq!(program.parameter("unused", 0), None);
    assert!(!codes.contains(&"E0220"), "{codes:?}");
}

#[test]
fn expressions_have_kinds_per_receiver() {
    let source = "<'
struct s {
    wide: bool;
    when wide'wide {
        extra: string;
    };
};
extend sys {
    p: s;
    run() is also {
        var n: int = p.extra;
    };
};
'>";
    let (program, codes) = typed(source);
    assert_eq!(codes, ["E0220"]);
    let start = source.find("p.extra").unwrap();
    let kinds: Vec<&Ty> = program
        .kinds()
        .filter(|(receiver, from, to, _)| {
            *receiver == Some("sys") && *from <= start + 2 && *to >= start + 7
        })
        .map(|(.., kind)| kind)
        .collect();
    assert!(kinds.contains(&&Ty::Str), "{kinds:?}");
}
