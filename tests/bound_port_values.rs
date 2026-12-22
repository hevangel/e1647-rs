use std::{fs, path::Path};

use e1647::hdl::InjectedSignals;

/// LANG-20 fixtures under `tests/fixtures/bound-port-values`: each `.e`
/// must parse, elaborate and type-check clean; its run diagnostics must
/// match `.expected` (`OK` when there are none) and its output `.out`.
#[test]
fn bound_port_value_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bound-port-values");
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
        let typing = e1647::typing::check_types(&elaborated);
        assert!(typing.is_empty(), "{path:?}: {typing:?}");
        let result = e1647::interp::run(&elaborated, 1);
        let actual = if result.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            result
                .diagnostics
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
            result.output,
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
    }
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

/// 0, 1, 0, 1 on `path` over cycles 0-3: three `change` edges.
fn toggles(signals: &mut InjectedSignals, path: &str) {
    for (cycle, value) in [0, 1, 0, 1].into_iter().enumerate() {
        signals.at(path, cycle as u64, value);
    }
}

#[test]
fn bound_event_ports_with_the_same_hdl_path_occur_once_per_edge() {
    // `a.p` and `b.p` both sample `top.clk` and are bound by
    // do_bind_unit(): each of the three edges occurs once on each port,
    // not once for its own sample plus once for the partner's.
    let mut signals = InjectedSignals::new();
    toggles(&mut signals, "top.clk");
    let result = run_with_signals(
        "unit mon_u {\n    p: in event_port is instance;\n    \
         keep p.hdl_path() == \"top.clk\";\n    !hits: uint;\n    \
         on p$ { hits += 1; };\n};\n\
         extend sys {\n    a: mon_u is instance;\n    b: mon_u is instance;\n    \
         connect_ports() is also { do_bind_unit(a, b); };\n    \
         run() is also { wait [5]*cycle; out(a.hits, \" \", b.hits, \"\\n\"); };\n};\n",
        signals,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "3 3\n");
}

#[test]
fn bound_event_ports_with_two_hdl_paths_occur_once_per_sampling_pass() {
    // `keep bind(p, q)` joins two sampled ports on different signals.
    // `top.x` toggles on cycles 1-3; `top.y` changes on cycle 1 only. A
    // cycle with an edge on either signal (or both) is one occurrence
    // on each port: three in all.
    let mut signals = InjectedSignals::new();
    toggles(&mut signals, "top.x");
    signals.at("top.y", 0, 0).at("top.y", 1, 1);
    let result = run_with_signals(
        "unit mon_u {\n    p: in event_port is instance;\n    \
         q: in event_port is instance;\n    \
         keep p.hdl_path() == \"top.x\";\n    keep q.hdl_path() == \"top.y\";\n    \
         keep bind(p, q);\n    !p_hits: uint;\n    !q_hits: uint;\n    \
         on p$ { p_hits += 1; };\n    on q$ { q_hits += 1; };\n};\n\
         extend sys {\n    m: mon_u is instance;\n    \
         run() is also { wait [5]*cycle; out(m.p_hits, \" \", m.q_hits, \"\\n\"); };\n};\n",
        signals,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "3 3\n");
}

#[test]
fn a_simple_port_reaches_hdl_through_its_bound_partner() {
    // `b.d` has no hdl_path(); bound to `a.d` (path `top.d`), it reads
    // the signal, and a write through it lands on the signal, read back
    // through `a.d`. A second member naming the same path is not a
    // conflict.
    let mut signals = InjectedSignals::new();
    signals.at("top.d", 0, 1);
    let result = run_with_signals(
        "unit drv_u {\n    d: inout simple_port of bit is instance;\n    \
         keep d.hdl_path() == \"top.d\";\n};\n\
         unit mon_u {\n    d: inout simple_port of bit is instance;\n};\n\
         extend sys {\n    a: drv_u is instance;\n    b: mon_u is instance;\n    \
         c: drv_u is instance;\n    \
         connect_ports() is also { do_bind_unit(a, b); do_bind_unit(c, b); };\n    \
         run() is also {\n        out(b.d$, \"\\n\");\n        b.d$ = 0;\n        \
         out(a.d$, \" \", c.d$, \"\\n\");\n    };\n};\n",
        signals,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.output, "1\n0 0\n");
}

/// LANG-26 fixtures under `tests/fixtures/bound-port-elab`: `keep bind`
/// sets are checked when the program is elaborated. Each `.e` must
/// parse; its elaboration diagnostics must match `.expected` (`OK` when
/// there are none).
#[test]
fn bound_port_elaboration_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bound-port-elab");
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
        let actual = if elaborated.diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            elaborated
                .diagnostics
                .iter()
                .map(|diagnostic| format!("{}\n", diagnostic.render()))
                .collect()
        };
        let expected = path.with_extension("expected");
        if std::env::var_os("E1647_BLESS").is_some() {
            fs::write(&expected, &actual).unwrap();
        }
        assert_eq!(actual, fs::read_to_string(expected).unwrap(), "{path:?}");
    }
}
