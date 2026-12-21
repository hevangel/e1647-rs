//! LANG-16: the `covers.*` coverage hierarchy configuration routines
//! (`set_per_inst_for_struct`, `set_unicov_hier`,
//! `set_cross_instance_collection`, `get_top_size_items`). The semantics
//! are implementation choices documented in docs/RUNTIME_CONFIG.md.

use std::{fs, path::Path, process::Command};

fn run(source: &str) -> e1647::interp::RunResult {
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    e1647::interp::run(&elaborated, 1)
}

/// A packet struct sampled under two agent units; `setup` and `body`
/// are spliced into sys's setup() and run().
fn agents(setup: &str, body: &str) -> String {
    format!(
        "struct packet {{
    event done;
    kind: bool;
    cover done is {{ item kind; }};
    fire() is {{ emit done; }};
}};
unit agent_u {{
    !p: packet;
    send(k: bool) is {{ p = new; p.kind = k; p.fire(); }};
}};
extend sys {{
    tx: agent_u is instance;
    rx: agent_u is instance;
    setup() is also {{ set_config(cover, mode, normal); {setup} }};
    run() is also {{ {body} }};
}};
"
    )
}

fn codes(result: &e1647::interp::RunResult) -> Vec<&'static str> {
    result
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

fn hits(item: &e1647::coverage::CoverItemData) -> Vec<u64> {
    item.buckets.iter().map(|bucket| bucket.hits).collect()
}

const SEND: &str = "tx.send(TRUE); rx.send(FALSE); rx.send(FALSE);";

#[test]
fn hierarchy_configuration_is_stored_and_reflected_in_the_report() {
    let result = run(&agents(
        "covers.set_per_inst_for_struct(\"packet\", \"agent_u\");",
        &format!(
            "covers.set_unicov_hier(tx, \"top.tx_agent\");
             covers.set_cross_instance_collection(\"packet.done.kind\", \"...\", TRUE);
             {SEND}"
        ),
    ));
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let hierarchy = &result.runtime_config.coverage_hierarchy;
    assert_eq!(
        hierarchy
            .per_inst_for_struct
            .get("packet")
            .map(String::as_str),
        Some("agent_u")
    );
    assert_eq!(
        hierarchy.unicov_hier.get("sys.tx").map(String::as_str),
        Some("top.tx_agent")
    );
    assert_eq!(
        hierarchy.cross_instance,
        vec![("packet.done.kind".to_owned(), "...".to_owned())]
    );

    let packet = &result.coverage[0];
    assert_eq!(packet.type_name, "packet");
    let labels: Vec<_> = packet
        .groups
        .iter()
        .map(|group| (group.unit_instance.as_deref(), group.samples))
        .collect();
    assert_eq!(labels, vec![(Some("top.tx_agent"), 1), (Some("sys.rx"), 2)]);
    assert_eq!(packet.cross_instance.len(), 1);
    let aggregate = &packet.cross_instance[0];
    assert_eq!(aggregate.group, "done");
    assert_eq!(aggregate.instances, vec!["top.tx_agent", "sys.rx"]);
    assert_eq!(aggregate.item.samples, 3);
    assert_eq!(hits(&aggregate.item), vec![2, 1]);
    assert_eq!(aggregate.item.grade(), Some(1.0));
}

#[test]
fn without_configuration_the_struct_collects_per_type() {
    let result = run(&agents("", SEND));
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let packet = &result.coverage[0];
    assert_eq!(packet.groups.len(), 1);
    assert_eq!(packet.groups[0].unit_instance, None);
    assert_eq!(hits(&packet.groups[0].items[0]), vec![2, 1]);
    assert!(packet.cross_instance.is_empty());
}

#[test]
fn cross_instance_patterns_select_labels_and_false_removes_the_aggregate() {
    let result = run(&agents(
        "covers.set_per_inst_for_struct(\"packet\", \"agent_u\");",
        &format!(
            "covers.set_cross_instance_collection(\"packet.done.kind\", \"sys.r*\", TRUE);
             covers.set_cross_instance_collection(\"packet.done.kind\", \"nomatch\", TRUE);
             covers.set_cross_instance_collection(\"packet.done.kind\", \"...\", TRUE);
             covers.set_cross_instance_collection(\"packet.done.kind\", \"...\", FALSE);
             {SEND}"
        ),
    ));
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let aggregates = &result.coverage[0].cross_instance;
    assert_eq!(aggregates.len(), 2);
    assert_eq!(aggregates[0].pattern, "sys.r*");
    assert_eq!(aggregates[0].instances, vec!["sys.rx"]);
    assert_eq!(hits(&aggregates[0].item), vec![2, 0]);
    // No matching instance: the schema's buckets with zero hits.
    assert!(aggregates[1].instances.is_empty());
    assert_eq!(hits(&aggregates[1].item), vec![0, 0]);
}

#[test]
fn set_per_inst_for_struct_survives_a_schema_rebuild_and_keeps_declared_scopes() {
    let result = run("unit outer_u { inner: inner_u is instance; };
unit inner_u {
    event a;
    event b;
    !n: bool;
    cover a using per_unit_instance = outer_u is { item n; };
    cover b is { item n; };
    fire() is { emit a; emit b; };
};
extend sys {
    o: outer_u is instance;
    setup() is also {
        set_config(cover, mode, normal);
        covers.set_per_inst_for_struct(\"inner_u\", \"inner_u\");
        set_config(cover, max_int_buckets, 4);
    };
    run() is also { o.inner.fire(); };
};
");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let labels: Vec<_> = result.coverage[0]
        .groups
        .iter()
        .map(|group| (group.name.as_str(), group.unit_instance.as_deref()))
        .collect();
    assert_eq!(
        labels,
        vec![("a", Some("sys.o")), ("b", Some("sys.o.inner"))]
    );
}

#[test]
fn get_top_size_items_orders_by_size_then_declaration() {
    let result = run("extend sys {
    event e;
    a: bool;
    b: uint;
    c: bool;
    cover e is {
        item a;
        item b: uint using ranges = { range([0..2], \"\", 1); };
        item c;
        cross a, b;
    };
    run() is also {
        out(covers.get_top_size_items(3), \"\\n\");
        out(covers.get_top_size_items(0).size(), \"\\n\");
        out(covers.get_top_size_items(10).size(), \"\\n\");
    };
};
");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        result.output,
        "[sys.e.cross_a__b, sys.e.b, sys.e.a]\n0\n4\n"
    );
}

#[test]
fn hierarchy_calls_report_precise_diagnostics() {
    let late = run(&agents(
        "",
        &format!("{SEND} covers.set_per_inst_for_struct(\"packet\", \"agent_u\");"),
    ));
    assert_eq!(codes(&late), vec!["E0402"]);
    assert!(
        late.diagnostics[0]
            .message
            .contains("after its coverage sampling starts")
    );
    assert!(
        late.runtime_config
            .coverage_hierarchy
            .per_inst_for_struct
            .is_empty()
    );

    for (call, code, text) in [
        (
            "covers.set_per_inst_for_struct(\"nope\", \"agent_u\")",
            "E0401",
            "unknown type 'nope'",
        ),
        (
            "covers.set_per_inst_for_struct(\"packet\", \"packet\")",
            "E0402",
            "not a declared unit type",
        ),
        (
            "covers.set_per_inst_for_struct(\"agent_u\", \"agent_u\")",
            "E0402",
            "has no cover groups",
        ),
        (
            "covers.set_per_inst_for_struct(\"packet\")",
            "E0402",
            "expects the struct type name",
        ),
        (
            "covers.set_unicov_hier(tx.p, \"x\")",
            "E0402",
            "expects a unit instance",
        ),
        (
            "covers.set_unicov_hier(tx, \"a b\")",
            "E0402",
            "invalid hierarchy path",
        ),
        (
            "covers.set_unicov_hier(tx, 1)",
            "E0402",
            "hierarchy path string",
        ),
        (
            "covers.set_unicov_hier(tx, \"h\"); covers.set_unicov_hier(rx, \"h\")",
            "E0402",
            "already labels another unit",
        ),
        (
            "covers.set_cross_instance_collection(\"packet.done.kind\", \"...\", TRUE)",
            "E0402",
            "requires a per-unit-instance group",
        ),
        (
            "covers.set_cross_instance_collection(\"packet.kind\", \"...\", TRUE)",
            "E0402",
            "expects \"type.group.item\"",
        ),
        (
            "covers.set_cross_instance_collection(\"packet.done.zz\", \"...\", TRUE)",
            "E0401",
            "no basic item 'zz'",
        ),
        (
            "covers.set_cross_instance_collection(\"packet.done.kind\", \"...\", 1)",
            "E0402",
            "an instance pattern string and a bool",
        ),
        (
            "covers.get_top_size_items(-1)",
            "E0402",
            "nonnegative item count",
        ),
        (
            "covers.get_top_size_items(\"x\")",
            "E0402",
            "nonnegative integer",
        ),
    ] {
        let result = run(&agents("", &format!("tx.send(TRUE); {call};")));
        assert_eq!(codes(&result), vec![code], "{call}");
        assert!(
            result.diagnostics[0].message.contains(text),
            "{call}: {}",
            result.diagnostics[0].message
        );
    }
}

#[test]
fn cross_instance_collection_rejects_derived_items() {
    let result = run("unit probe_u {
    event e;
    !a: bool;
    !b: bool;
    cover e using per_unit_instance is { item a; item b; cross a, b; };
};
extend sys {
    probe: probe_u is instance;
    run() is also {
        covers.set_cross_instance_collection(\"probe_u.e.cross_a__b\", \"...\", TRUE);
    };
};
");
    assert_eq!(codes(&result), vec!["E0402"]);
    assert!(result.diagnostics[0].message.contains("is a derived item"));
}

#[test]
fn cli_report_prints_hierarchy_labels_and_cross_instance_aggregates() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coverage-hierarchy");
    let output = Command::new(env!("CARGO_BIN_EXE_e1647"))
        .args(["run", "--coverage", "--seed", "1"])
        .arg(fixtures.join("report.e"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        fs::read_to_string(fixtures.join("report.stdout")).unwrap()
    );
}
