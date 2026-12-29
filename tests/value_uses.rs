//! TS-01 value-use binding: every use in the fixtures and examples is
//! resolved, ambiguous or unresolved with a reason, and the bindings follow
//! the interpreter's shadowing and lifetime rules.

use e1647::lexer::{Token, TokenKind};
use e1647::resolve::uses::{self, UseTable, UseTarget};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn sources(dir: PathBuf, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(path, out);
        } else if path.extension().is_some_and(|e| e == "e") {
            out.push(path);
        }
    }
}

/// Every `Expr::Ident` and `Expr::StaticAccess` in a syntax tree's debug
/// form, which covers each node without a second hand-written walk:
/// `(name, start byte)`.
fn value_uses_in(dump: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (start, position) in [
        ("Ident { name: \"", "\", span: (Position { byte: "),
        (
            "StaticAccess { type_name: \"",
            "member_span: (Position { byte: ",
        ),
    ] {
        for part in dump.split(start).skip(1) {
            let Some((mut name, rest)) = part.split_once(position) else {
                continue;
            };
            if start.starts_with("Static") {
                name = name
                    .split_once("member: \"")
                    .and_then(|(_, rest)| rest.split_once('"'))
                    .map(|(member, _)| member)
                    .unwrap();
            }
            let byte = rest.split(',').next().unwrap().parse().unwrap();
            out.push((name.to_owned(), byte));
        }
    }
    out
}

/// The identifiers in the constant and predicate values of coverage
/// options: `(name, start byte)`.
fn option_values(tokens: &[Token]) -> Vec<(&str, usize)> {
    let text = |index: usize| match tokens.get(index).map(|token| &token.kind) {
        Some(TokenKind::Identifier(text) | TokenKind::Punctuation(text)) => text.as_str(),
        Some(TokenKind::Keyword(text)) => text.as_str(),
        _ => "",
    };
    let mut out = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let TokenKind::Identifier(name) = &token.kind else {
            continue;
        };
        let key = |option: &str| (1..index).any(|at| text(at) == "=" && text(at - 1) == option);
        let value = [
            "at_least",
            "weight",
            "ranges",
            "ignore",
            "illegal",
            "instance_ignore",
            "instance_illegal",
            "when",
            "instance_no_collect",
        ]
        .into_iter()
        .any(key);
        let member = index > 0 && text(index - 1) == ".";
        let type_name = (1..=2).any(|back| index >= back && text(index - back) == "is");
        if value && !member && !type_name && !matches!(text(index + 1), "=" | "(") {
            out.push((name.as_str(), token.start.byte));
        }
    }
    out
}

/// The names no declaration, define or predefined name supplies, by file.
/// Each is wrong on purpose or undeclared in a parse-only fixture.
const UNKNOWN: &[(&str, &[&str])] = &[
    ("call-boundaries.e", &["unknown"]),
    // A predefined routine this stage lacks; TS-11 does not report it.
    ("conservative.e", &["min"]),
    ("define_in_excluded_branch_ignored.e", &["N"]),
    ("expect_member.e", &["smp"]),
    ("initializer-context.e", &["flag"]),
    ("scopes.e", &["later", "mystery"]),
    ("static-body.e", &["label"]),
    // Instance members used bare in a static method (E0746).
    ("static_misuse.e", &["size", "x"]),
    // `it` is not bound inside `new .. with`, as at run time.
    ("template_declaration.e", &["it"]),
    (
        "uncertain-and-constants.e",
        &["unknown_value", "unresolved"],
    ),
    (
        "uncertain.e",
        &["UNKNOWN_LIMIT", "UNKNOWN_WIDTH", "unbound"],
    ),
    ("unknown-name.e", &["nowhere"]),
    (
        "unknowns-and-constants.e",
        &["unknown_static", "unknown_value"],
    ),
    ("unknowns-and-events.e", &["unknown", "unknown_list"]),
    (
        "unresolved.e",
        &["absent", "missing", "missing_target", "nothing_here"],
    ),
    ("valid.e", &["unknown_routine"]),
];

#[test]
fn every_value_use_in_fixtures_and_examples_is_bound_or_explained() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(root.join("tests/fixtures"), &mut files);
    sources(root.join("examples"), &mut files);
    files.sort();
    let mut unlisted = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    let (mut checked, mut resolved, mut ambiguous) = (0, 0, 0);
    for path in files {
        let source = fs::read_to_string(&path).unwrap();
        let parsed = e1647::parser::parse(&source);
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let elaborated = parsed.elaborate();
        let table = e1647::typing::bind_value_uses(&elaborated);
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        for used in table.uses() {
            match &used.target {
                UseTarget::Resolved(id) => {
                    assert!(table.binding(&elaborated.names, *id).is_some());
                    resolved += 1;
                }
                UseTarget::Ambiguous(ids) => {
                    assert!(ids.len() > 1, "{file}: {used:?}");
                    for id in ids {
                        assert!(table.binding(&elaborated.names, *id).is_some());
                    }
                    ambiguous += 1;
                }
                UseTarget::Unresolved(reason) => {
                    if *reason == uses::UNKNOWN_NAME {
                        unknown.insert((file.clone(), used.name.clone()));
                    }
                }
            }
        }
        let seen: BTreeSet<(&str, usize)> = table
            .uses()
            .iter()
            .map(|used| (used.name.as_str(), used.span.0.byte))
            .collect();
        // Coverage option values are kept as tokens, so check them there.
        for ty in &elaborated.types {
            for group in &ty.covers {
                let lists = group.options.iter();
                for tokens in lists.chain(group.items.iter().map(|item| &item.using)) {
                    for (name, byte) in option_values(tokens) {
                        checked += 1;
                        if !seen.contains(&(name, byte)) {
                            unlisted.insert((file.clone(), name.to_owned(), byte));
                        }
                    }
                }
            }
        }
        let trees = [
            format!("{:?}", parsed.declarations),
            format!(
                "{:?}{:?}{:?}{:?}",
                elaborated.types,
                elaborated.static_fields,
                elaborated.static_methods,
                elaborated.static_ons
            ),
        ];
        for tree in trees {
            for (name, byte) in value_uses_in(&tree) {
                checked += 1;
                // The `index` of `using index (name)` is syntax.
                let syntax = name == "index" && source[..byte].trim_end().ends_with("using");
                if !syntax && !seen.contains(&(name.as_str(), byte)) {
                    unlisted.insert((file.clone(), name, byte));
                }
            }
        }
    }
    assert!(unlisted.is_empty(), "uses with no binding: {unlisted:?}");
    let expected: BTreeSet<(String, String)> = UNKNOWN
        .iter()
        .flat_map(|(file, names)| {
            names
                .iter()
                .map(|name| ((*file).to_owned(), (*name).to_owned()))
        })
        .collect();
    assert_eq!(unknown, expected);
    assert!(
        checked > 10_000 && resolved > 10_000 && ambiguous > 0,
        "{checked} {resolved} {ambiguous}"
    );
}

/// Run a program in which every declaration of a name holds its own source
/// line (`DECL`) and `SHOW(name)` prints what the runtime reads. The
/// binding of each shown use must name the declaration that was read:
/// exactly when resolved, among the candidates when ambiguous.
fn differential(program: &str) -> Vec<bool> {
    // `PARAM` is the line declaring the parameter `x`.
    let parameter = program
        .lines()
        .position(|line| line.contains("(x: uint)"))
        .map_or(0, |index| index + 1)
        .to_string();
    let source: String = program
        .lines()
        .enumerate()
        .map(|(index, line)| {
            let number = (index + 1).to_string();
            let mut line = line.replace("PARAM", &parameter).replace("DECL", &number);
            while let Some(start) = line.find("SHOW(") {
                let end = start + line[start..].find(')').unwrap();
                let name = line[start + 5..end].to_owned();
                line.replace_range(
                    start..=end,
                    &format!("out(\"{number} {name} \", {name}, \"\\n\")"),
                );
            }
            line + "\n"
        })
        .collect();
    let parsed = e1647::parser::parse(&source);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = parsed.elaborate();
    assert!(
        elaborated.diagnostics.is_empty(),
        "{:?}",
        elaborated.diagnostics
    );
    let table: UseTable = e1647::typing::bind_value_uses(&elaborated);
    let result = e1647::interp::run(&elaborated, 7);
    assert!(
        result.diagnostics.is_empty(),
        "{:?}\n{}",
        result.diagnostics,
        result.output
    );
    let mut exact = Vec::new();
    for shown in result.output.lines() {
        let mut words = shown.split(' ');
        let (Some(line), Some(name), Some(value)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        let name = name.strip_prefix("me.").unwrap_or(name);
        let (line, value): (usize, usize) = (line.parse().unwrap(), value.parse().unwrap());
        let targets: Vec<&UseTarget> = table
            .uses()
            .iter()
            .filter(|used| used.name == name && used.span.0.line == line)
            .map(|used| &used.target)
            .collect();
        assert!(!targets.is_empty(), "no binding for {shown}");
        for target in targets {
            let (ids, resolved) = match target {
                UseTarget::Resolved(id) => (vec![*id], true),
                UseTarget::Ambiguous(ids) => (ids.clone(), false),
                UseTarget::Unresolved(reason) => panic!("{shown}: unresolved, {reason}"),
            };
            let lines: Vec<usize> = ids
                .iter()
                .map(|id| table.binding(&elaborated.names, *id).unwrap().span.0.line)
                .collect();
            assert!(lines.contains(&value), "{shown}: bound to lines {lines:?}");
            exact.push(resolved);
        }
    }
    exact
}

#[test]
fn bindings_follow_the_frame_lifetime_of_locals() {
    let exact = differential(
        "<'
struct s {
    !x: uint = DECL;
    !y: uint = DECL;
    !flag: bool = TRUE;
    params(x: uint) is {
        SHOW(x);
    };
    blocks() is {
        SHOW(x);
        if flag { var x: uint = DECL; SHOW(x); };
        SHOW(x);
        if not flag { var y: uint = DECL; };
        SHOW(y);
    };
    both() is {
        if flag { var x: uint = DECL; } else { var y: uint = DECL; };
        SHOW(x);
    };
    loops() is {
        for i from 1 to 2 {
            SHOW(x);
            var x: uint = DECL;
        };
        SHOW(x);
        var n: uint = 0;
        while n < 1 { var y: uint = DECL; n += 1; };
        SHOW(y);
    };
    repeats() is {
        repeat { var x: uint = DECL; } until TRUE;
        SHOW(x);
    };
    cases() is {
        case flag { TRUE: { var x: uint = DECL; }; FALSE: { }; };
        SHOW(x);
    };
    checks() is {
        check that flag else { var x: uint = DECL; };
        SHOW(x);
    };
    caller() is {
        var x: uint = DECL;
        callee();
        SHOW(x);
    };
    callee() is {
        SHOW(x);
    };
};
extend sys {
    p: s;
    run() is also {
        p.params(PARAM);
        p.blocks();
        p.both();
        p.loops();
        p.repeats();
        p.cases();
        p.checks();
        p.caller();
    };
};
'>",
    );
    assert!(exact.len() >= 15, "{exact:?}");
    // Parameters, declarations on every path and fresh frames are exact.
    assert!(
        exact.iter().filter(|resolved| **resolved).count() >= 5,
        "{exact:?}"
    );
    assert!(exact.contains(&false));
}

#[test]
fn bindings_follow_what_the_runtime_restores() {
    let exact = differential(
        "<'
struct s {
    !x: uint = DECL;
    !it: uint = DECL;
    items() is {
        for each (x) in {DECL} { SHOW(x); };
        SHOW(x);
    };
    nested() is {
        for each in {DECL} {
            SHOW(it);
            for each in {DECL} { SHOW(it); };
            SHOW(it);
        };
        SHOW(it);
    };
    restored() is {
        var r: uint = evaluate uint { var x: uint = DECL; SHOW(x); value = x; };
        SHOW(x);
    };
    predicates() is {
        var l: list of uint = {DECL};
        check that l.has(it > 0) else { };
        SHOW(it);
    };
    created() is {
        var x: uint = DECL;
        var other: s = new with { SHOW(x); };
        SHOW(x);
    };
};
extend sys {
    p: s;
    run() is also {
        p.items();
        p.nested();
        p.restored();
        p.predicates();
        p.created();
    };
};
'>",
    );
    assert!(exact.len() >= 10, "{exact:?}");
}

#[test]
fn bindings_follow_member_static_and_enumerand_order() {
    let exact = differential(
        "<'
type color: [red = DECL, green = DECL];
struct base {
    static count: uint = DECL;
    !x: uint = DECL;
};
struct s like base {
    !y: uint = DECL;
    members() is {
        SHOW(x);
        SHOW(y);
        SHOW(count);
    };
    shadowed() is {
        var count: uint = DECL;
        SHOW(count);
        var x: uint = DECL;
        SHOW(x);
        SHOW(me.x);
    };
};
extend sys {
    p: s;
    run() is also {
        p.members();
        p.shadowed();
    };
};
'>",
    );
    assert!(exact.len() >= 5, "{exact:?}");
}

/// Copies of one method body bind per receiver type: each template
/// instance and subtype has its own `item`.
#[test]
fn copies_of_a_body_bind_per_receiver() {
    let parsed = e1647::parser::parse(
        "<'\ntemplate struct box of (<t'type>) { item: <t'type>; get(): <t'type> is { \
         return item; }; };\nstruct user { a: box of (int); b: box of (bool); };\n'>",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let elaborated = parsed.elaborate();
    let table = e1647::typing::bind_value_uses(&elaborated);
    let receivers: BTreeSet<&str> = table
        .uses()
        .iter()
        .filter(|used| used.name == "item" && matches!(used.target, UseTarget::Resolved(_)))
        .filter_map(|used| used.receiver.as_deref())
        .collect();
    assert!(
        receivers.contains("box of (int)") && receivers.contains("box of (bool)"),
        "{receivers:?}"
    );
}

/// Where a local may or may not have replaced a field of another kind, the
/// use has no definite kind, so the pass reports nothing. Block scoping
/// read the field here and reported `E0220`, though the runtime reads the
/// local.
#[test]
fn a_local_that_may_be_bound_leaves_the_kind_open() {
    let source = |body: &str| {
        format!(
            "<'\nstruct s {{ !x: string; !c: bool; m() is {{ {body} var y: uint = x; }}; }};\n'>"
        )
    };
    let codes = |body: &str| {
        let parsed = e1647::parser::parse(&source(body));
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        e1647::typing::check_types(&parsed.elaborate())
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(""), ["E0220"]);
    assert!(codes("if c { var x: uint = 1; };").is_empty());
}
