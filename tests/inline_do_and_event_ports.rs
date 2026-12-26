use std::{fs, path::Path};

use e1647::hdl::{InjectedSignals, Mvl};

/// LANG-13 fixtures under `tests/fixtures/<directory>`: each `.e` must
/// parse and elaborate clean; its type and run diagnostics must match
/// `.expected` (`OK` when there are none) and its output `.out`. A
/// sequence body's error ends that body and is reported in the output as
/// `sequence <name>: <diagnostic>`.
fn check_fixture_directory(directory: &str) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(directory);
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
        assert!(
            parsed.diagnostics.is_empty(),
            "{path:?}: {:?}",
            parsed.diagnostics
        );
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        assert!(
            elaborated.diagnostics.is_empty(),
            "{path:?}: {:?}",
            elaborated.diagnostics
        );
        let mut diagnostics = e1647::typing::check_types(&elaborated);
        let output = if diagnostics.is_empty() {
            let result = e1647::interp::run(&elaborated, 1);
            diagnostics = result.diagnostics;
            result.output
        } else {
            String::new()
        };
        let actual = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        assert_eq!(
            actual,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{path:?}"
        );
        assert_eq!(
            normalize_unsatisfiable(&output),
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
    }
}

/// The E0407 wording depends on the solver backend (the enumerating
/// sampler's attempt count, `solver-pumpkin`'s proof), so a fixture's
/// `.out` records the code only: `error[E0407]: <unsatisfiable>`.
fn normalize_unsatisfiable(output: &str) -> String {
    output
        .lines()
        .map(|line| match line.split_once("error[E0407]: ") {
            Some((prefix, _)) => format!("{prefix}error[E0407]: <unsatisfiable>\n"),
            None => format!("{line}\n"),
        })
        .collect()
}

#[test]
fn inline_do_keeping_fixtures() {
    check_fixture_directory("inline-do-keeping");
}

#[test]
fn event_port_binding_fixtures() {
    check_fixture_directory("event-port-binding");
}

fn run_with_signals(source: &str, signals: InjectedSignals) -> e1647::interp::RunResult {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let typing = e1647::typing::check_types(&elaborated);
    assert!(typing.is_empty(), "{typing:?}");
    e1647::interp::run_with_signals(&elaborated, 1, signals)
}

/// One MVL history on `top.sig`: 0, X, 1, Z, 1, L, H, 0, 1.
fn mvl_history() -> InjectedSignals {
    let mut signals = InjectedSignals::new();
    for (cycle, state) in [
        Mvl::Zero,
        Mvl::X,
        Mvl::One,
        Mvl::Z,
        Mvl::One,
        Mvl::L,
        Mvl::H,
        Mvl::Zero,
        Mvl::One,
    ]
    .into_iter()
    .enumerate()
    {
        signals.at_mvl("top.sig", cycle as u64, state);
    }
    signals
}

fn edge_count(edge: &str) -> String {
    let source = format!(
        "unit mon_u {{\n    p: in event_port is instance;\n    \
         keep p.hdl_path() == \"top.sig\";\n    keep p.edge() == {edge};\n    \
         !hits: uint;\n    on p$ {{ hits += 1; }};\n}};\n\
         extend sys {{\n    m: mon_u is instance;\n    run() is also {{\n        \
         wait [10]*cycle;\n        out(m.hits, \"\\n\");\n    }};\n}};\n"
    );
    let result = run_with_signals(&source, mvl_history());
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.output
}

#[test]
fn event_port_mvl_edges_compare_two_state_levels() {
    // 0 -> X -> 1 -> Z -> 1 -> L -> H -> 0 -> 1. `rise` and `fall` need
    // a 0-to-1 / 1-to-0 transition between two-state levels (MVL_L and
    // MVL_H count as 0 and 1); a pass through X or Z fires neither.
    assert_eq!(edge_count("rise"), "2\n");
    assert_eq!(edge_count("fall"), "2\n");
    assert_eq!(edge_count("change"), "4\n");
    // `any_change` fires on every change of the sampled state.
    assert_eq!(edge_count("any_change"), "8\n");
}

#[test]
fn event_port_mvl_integer_samples_keep_the_integer_rule() {
    // An integer-only history keeps the integer edge rule, and an
    // integer 0/1 next to the strong MVL state of the same level is no
    // change.
    let mut signals = InjectedSignals::new();
    signals
        .at("top.sig", 0, 0)
        .at_mvl("top.sig", 1, Mvl::Zero)
        .at("top.sig", 2, 1)
        .at_mvl("top.sig", 3, Mvl::One);
    let result = run_with_signals(
        "unit mon_u {\n    p: in event_port is instance;\n    \
         keep p.hdl_path() == \"top.sig\";\n    keep p.edge() == any_change;\n    \
         !hits: uint;\n    on p$ { hits += 1; };\n};\n\
         extend sys {\n    m: mon_u is instance;\n    run() is also {\n        \
         wait [5]*cycle;\n        out(m.hits, \"\\n\");\n    };\n};\n",
        signals,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "1\n");
}

#[test]
fn sampled_event_port_edges_reach_bound_ports() {
    // The HDL-sampled port `a.p` (declared without `$`, so its event is
    // `p$`) is bound by do_bind_unit() to `b.p`, which has no HDL path:
    // each sampled edge occurs on both ports. The unbound `c.p` never
    // occurs.
    let mut signals = InjectedSignals::new();
    signals
        .at("top.a", 0, 0)
        .at("top.a", 1, 1)
        .at("top.a", 2, 0);
    let result = run_with_signals(
        "unit sampled_u {\n    p: in event_port is instance;\n    \
         keep p.hdl_path() == \"top.a\";\n    on p$ { out(\"A\\n\"); };\n};\n\
         unit listener_u {\n    p: in event_port is instance;\n    \
         on p$ { out(\"B\\n\"); };\n};\n\
         extend sys {\n    a: sampled_u is instance;\n    b: listener_u is instance;\n    \
         c: listener_u is instance;\n    \
         connect_ports() is also { do_bind_unit(a, b); };\n    \
         run() is also { wait [3]*cycle; out(\"END\\n\"); };\n};\n",
        signals,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "A\nB\nA\nB\nEND\n");
}

#[test]
fn simple_port_read_of_an_mvl_state_without_a_level_is_a_one_bit_vector() {
    // HDL-03: a port read of an MVL X is a 1-bit vector, where the earlier
    // integer-only transport failed with E0408. A two-state MVL level
    // still reads as its integer. `hdl_get` stays integer-only.
    let mut signals = InjectedSignals::new();
    signals
        .at_mvl("top.d", 0, Mvl::H)
        .at_mvl("top.d", 1, Mvl::X);
    let result = run_with_signals(
        "extend sys {\n    d: in simple_port of bit is instance;\n    \
         keep d.hdl_path() == \"top.d\";\n    run() is also {\n        \
         out(d$, \"\\n\");\n        wait cycle;\n        out(d$, \"\\n\");\n        \
         out(hdl_get(\"top.d\"), \"\\n\");\n    };\n};\n",
        signals,
    );
    assert_eq!(result.output, "1\n1'bx\n");
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].code, "E0408");
    assert!(
        result.diagnostics[0].message.contains("MVL_X"),
        "{:?}",
        result.diagnostics
    );
}
