//! EX-05: scheduled sequences, run-phase coordination and end of run.

use std::{fs, path::Path, process::Command};

#[test]
fn testbench_fixtures() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/testbench");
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
        let stderr = String::from_utf8(result.stderr).unwrap();
        let expected =
            |extension| fs::read_to_string(path.with_extension(extension)).unwrap_or_default();
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            expected("out"),
            "{path:?}"
        );
        assert_eq!(
            stderr.replace(&path.display().to_string(), "<source>"),
            expected("err"),
            "{path:?}"
        );
    }
    assert_eq!(count, 3);
}
