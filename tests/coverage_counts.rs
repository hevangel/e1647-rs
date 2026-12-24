use e1647::coverage::CoverageCount;

#[test]
fn count_only_hits_are_readable_without_changing_mode() {
    let source = r#"
extend sys {
    event cg;
    !n: uint = 0;
    cover cg is { item n: uint; };
    setup() is also { set_config(cover, mode, count_only); };
    run() is also {
        emit cg;
        n = 1;
        emit cg;
    };
};
"#;
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let counts: Vec<CoverageCount> = result
        .coverage
        .iter()
        .flat_map(|coverage| coverage.counts())
        .collect();
    let n_hits: u64 = counts
        .iter()
        .filter(|count| count.group == "cg" && count.item == "n")
        .map(|count| count.hits)
        .sum();
    assert_eq!(n_hits, 2, "{counts:?}");
}

#[test]
fn enum_items_get_declaration_order_buckets() {
    let source = r#"
        type color: [red, green, blue];
        extend sys {
            event cg;
            !c: color = red;
            cover cg is { item c: color; };
            setup() is also { set_config(cover, mode, count_only); };
            run() is also {
                c = green; emit cg;
                c = blue; emit cg;
            };
        };
    "#;
    let parsed = e1647::parser::parse(source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = e1647::elab::elaborate(&parsed.declarations);
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let result = e1647::interp::run(&elaborated, 1);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let counts: Vec<CoverageCount> = result
        .coverage
        .iter()
        .flat_map(|coverage| coverage.counts())
        .filter(|count| count.item == "c")
        .collect();
    let hit = |label: &str| {
        counts
            .iter()
            .find(|count| count.bucket.as_deref() == Some(label))
            .map(|count| count.hits)
            .unwrap_or_default()
    };
    assert_eq!(hit("red"), 0, "{counts:?}");
    assert_eq!(hit("green"), 1, "{counts:?}");
    assert_eq!(hit("blue"), 1, "{counts:?}");
    assert_eq!(
        result.coverage[0].groups[0].items[0].note, None,
        "enum items with a finite domain should be gradeable"
    );
}
