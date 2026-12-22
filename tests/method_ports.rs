use std::{fs, path::Path};

/// LANG-19 fixtures: method ports (9.13). Each fixture must type-check
/// clean; its run diagnostics must match `.expected` (`OK` when there
/// are none) and its output `.out`.
#[test]
fn method_port_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/method-ports");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "e"))
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            !name.starts_with("static-") && !name.starts_with("typing-")
        })
        .collect();
    paths.sort();
    assert!(paths.len() >= 3);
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

/// Declaration errors found at elaboration (`E0430`): each `static-*.e`
/// fixture parses and its elaboration diagnostics match `.expected`.
#[test]
fn method_port_declaration_errors() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/method-ports");
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension == "e")
                && path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("static-")
        })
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
        let actual: String = elaborated
            .diagnostics
            .iter()
            .map(|diagnostic| format!("{}\n", diagnostic.render()))
            .collect();
        assert_eq!(
            actual,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{path:?}"
        );
    }
}

#[test]
fn method_type_and_port_parse_shape() {
    let parsed = e1647::parser::parse(
        "method_type m_t(a: int, b: string): bool;\nunit u { p: out method_port of m_t is instance; };\n",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert_eq!(
        parsed.declarations[0].kind,
        e1647::ast::DeclarationKind::MethodType
    );
    assert_eq!(parsed.declarations[0].name, "m_t");
    let e1647::ast::Member::Method(signature) = &parsed.declarations[0].members[0] else {
        panic!("method_type keeps its signature as a method member");
    };
    assert_eq!(signature.params.len(), 2);
    assert!(signature.return_type.is_some());
    let e1647::ast::Member::Port(port) = &parsed.declarations[1].members[0] else {
        panic!("expected a port member");
    };
    assert_eq!(
        port.method_type.as_ref().map(|(n, _)| n.as_str()),
        Some("m_t")
    );
}

/// Static type errors of calls through an `out` method port (`typing-*`
/// fixtures): the type checker reports argument kinds and counts against
/// the `method_type` before run time.
#[test]
fn method_port_call_typing_errors() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/method-ports");
    let path = directory.join("typing-call.e");
    let parsed = e1647::parser::parse(&fs::read_to_string(&path).unwrap());
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let actual: String = e1647::typing::check_types(&elaborated)
        .iter()
        .map(|diagnostic| format!("{}\n", diagnostic.render()))
        .collect();
    assert_eq!(
        actual,
        fs::read_to_string(path.with_extension("expected")).unwrap()
    );
}

#[test]
fn method_type_accepts_annotations() {
    let parsed = e1647::parser::parse("@note(text = \"x\")\nmethod_type m_t(a: int): bool;\n");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let declaration = &parsed.declarations[0];
    assert_eq!(declaration.kind, e1647::ast::DeclarationKind::MethodType);
    assert_eq!(declaration.annotations.len(), 1);
    assert_eq!(declaration.annotations[0].name, "note");
    // An attachment before an unrelated statement-like word still errors.
    let rejected = e1647::parser::parse("@note\nmethod_type;\n");
    assert!(!rejected.diagnostics.is_empty());
}
