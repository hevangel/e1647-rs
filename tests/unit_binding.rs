use std::{fs, path::Path};

/// LANG-14 fixtures: `rerun()` (28.3.5.1) and the 9.13 binding routines
/// `do_bind_unit()`, `connect()` and `remap_hdl_path()`. Each fixture
/// must type-check clean; its run diagnostics must match `.expected`
/// (`OK` when there are none) and its output `.out`.
#[test]
fn unit_binding_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unit-binding");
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
        let type_diagnostics = e1647::typing::check_types(&elaborated);
        assert!(
            type_diagnostics.is_empty(),
            "{path:?}: {type_diagnostics:?}"
        );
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
