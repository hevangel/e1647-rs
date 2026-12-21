use std::{fs, path::Path};

use e1647::hdl::InjectedSignals;

/// The injected signal history of each LANG-23 fixture under
/// `tests/fixtures/event-port-remap`: `top.old` toggles 0, 1, 0, 1 over
/// cycles 0-3 (three `change` edges); `top.new` has one edge (cycle 2)
/// except in `gained-path`, where it toggles like `top.old`; `top.a`
/// holds 1 and `top.b` holds 0.
fn signals_for(stem: &str) -> InjectedSignals {
    let mut signals = InjectedSignals::new();
    for (cycle, value) in [0, 1, 0, 1].into_iter().enumerate() {
        signals.at("top.old", cycle as u64, value);
    }
    if stem == "gained-path" {
        for (cycle, value) in [0, 1, 0, 1].into_iter().enumerate() {
            signals.at("top.new", cycle as u64, value);
        }
    } else {
        signals.at("top.new", 0, 0).at("top.new", 2, 1);
    }
    signals.at("top.a", 0, 1).at("top.b", 0, 0);
    signals
}

/// Each `.e` must parse, elaborate and type-check clean; run against
/// its injected signals, its diagnostics must match `.expected` (`OK`
/// when there are none) and its output `.out`.
#[test]
fn event_port_remap_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/event-port-remap");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 5);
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
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let result = e1647::interp::run_with_signals(&elaborated, 1, signals_for(stem));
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
