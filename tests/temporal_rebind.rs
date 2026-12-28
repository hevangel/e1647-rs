//! TMP-04: rebinding of event references between attempts and indexed
//! temporal paths.

use std::{fs, path::Path, process::Command};

fn run(path: &Path) -> (String, String) {
    let result = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(path)
        .output()
        .expect("CLI starts");
    let stderr = String::from_utf8(result.stderr).unwrap();
    (
        String::from_utf8(result.stdout).unwrap(),
        stderr.replace(&path.display().to_string(), "<source>"),
    )
}

#[test]
fn rebinding_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/temporal-rebind");
    let mut count = 0;
    for entry in fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "e") {
            continue;
        }
        count += 1;
        let (stdout, stderr) = run(&path);
        let expected =
            |extension| fs::read_to_string(path.with_extension(extension)).unwrap_or_default();
        assert_eq!(stdout, expected("out"), "{path:?}");
        assert_eq!(stderr, expected("err"), "{path:?}");
    }
    assert_eq!(count, 3);
}

#[test]
fn a_rule_bound_to_too_many_events_reports_and_keeps_a_binding() {
    let source = "<'
struct item_s { event go; };
extend sys {
    !items: list of item_s;
    !idx: uint;
    expect @items[idx].go => eventually @items[idx].go;
    pre_generate() is also { for i from 0 to 70 { items.add(new item_s); }; };
    run() is also {
        for i from 0 to 70 { idx = i; wait cycle; };
    };
};
'>
";
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    let result = e1647::interp::run(&elaborated, 1);
    let codes: Vec<_> = result.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["E0900"]);
}
