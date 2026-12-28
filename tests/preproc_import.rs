use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn imported_defines_reach_replacements_and_conditionals_in_include_order() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "e1647-preproc-import-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    fs::write(dir.join("imported.e"), "#define N 3\n").expect("imported source");
    let main = dir.join("main.e");
    let source = r#"import imported;
extend sys {
    run() is also {
        #ifdef N {
            var x: uint = N;
            out(x, "\n");
        } #else {
            out(0, "\n");
        };
    };
};
"#;
    fs::write(&main, source).expect("main source");

    let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(&main)
        .arg("--seed")
        .arg("1")
        .output()
        .expect("run e1647");

    let _ = fs::remove_dir_all(&dir);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "3\n");
}
