//! TMP-02: value history of temporal operands.

use std::{fs, path::Path, process::Command};

#[test]
fn value_history_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/temporal-values");
    let mut count = 0;
    for entry in fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "e") {
            continue;
        }
        count += 1;
        let result = Command::new(env!("CARGO_BIN_EXE_e1647"))
            .arg("run")
            .arg(&path)
            .output()
            .expect("CLI starts");
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            fs::read_to_string(path.with_extension("out")).unwrap(),
            "{path:?}"
        );
        assert!(result.stderr.is_empty(), "{path:?}: {:?}", result.stderr);
    }
    assert_eq!(count, 3);
}
