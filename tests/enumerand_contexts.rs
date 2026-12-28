//! TS-01: a bare enumerand several types declare takes the list element
//! type in list literals and list mutators (4.17.7).

use std::process::Command;

fn run(source: &str) -> String {
    let path = std::env::temp_dir().join(format!("e1647_enum_ctx_{}.e", std::process::id()));
    std::fs::write(&path, source).expect("write source");
    let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .arg("run")
        .arg(&path)
        .output()
        .expect("run the interpreter");
    std::fs::remove_file(&path).ok();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("utf-8 output")
}

#[test]
fn list_items_bind_to_the_element_type() {
    // `red` is ordinal 2 of `a_t` and ordinal 0 of `b_t`; only the latter
    // lies in `[red..y]`.
    let output = run("<'
type a_t: [x, z, red];
type b_t: [red, y];
extend sys {
    run() is also {
        var q: list of b_t;
        q.add(red);
        out(q[0] in [red..y]);
        q.push0(red);
        out(q[0] in [red..y]);
        q.insert(0, red);
        out(q[0] in [red..y]);
        var lit: list of b_t = {red; y};
        out(lit[0] in [red..y]);
        q = {y};
        q.add({red});
        out(q[1] in [red..y]);
        var rows: list of list of b_t;
        rows.add({red});
        out(rows[0][0] in [red..y]);
    };
};
'>
");
    assert_eq!(output.replace('\n', ""), "TRUETRUETRUETRUETRUETRUE");
}
