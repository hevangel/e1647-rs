use std::{fs, path::Path};

/// GEN-07 keep-form fixtures: every `tests/fixtures/keep-forms/*.e`
/// passes parsing, elaboration and typing as its `.expected` says, then
/// runs (seed 1) with exactly the run diagnostics of its `.diagnostics`
/// file (absent: none) and the output of its `.out` file.
#[test]
fn keep_form_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keep-forms");
    let mut paths: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "e"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no keep-form fixtures");
    let render = |diagnostics: &[e1647::diagnostic::Diagnostic]| -> String {
        diagnostics
            .iter()
            .map(|d| format!("{}\n", d.render()))
            .collect()
    };
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        let parsed = e1647::parser::parse(&source);
        let elaborated = e1647::elab::elaborate(&parsed.declarations);
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(elaborated.diagnostics.iter().cloned());
        diagnostics.extend(e1647::typing::check_types(&elaborated));
        let actual = if diagnostics.is_empty() {
            "OK\n".to_owned()
        } else {
            render(&diagnostics)
        };
        assert_eq!(
            actual,
            fs::read_to_string(path.with_extension("expected")).unwrap(),
            "{}",
            path.display()
        );
        let run = e1647::interp::run(&elaborated, 1);
        let expected_run =
            fs::read_to_string(path.with_extension("diagnostics")).unwrap_or_default();
        assert_eq!(render(&run.diagnostics), expected_run, "{}", path.display());
        assert_eq!(
            run.output,
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{}",
            path.display()
        );
    }
}
