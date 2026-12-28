use e1647::solve::Solver;
use std::env;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "Usage: e1647 <command> <source.e> [--seed N] [--coverage] [--ucd-load FILE] [--ucd-save FILE]\nCommands:\n  tokens  tokenize the source (does not parse)\n  parse   parse the source and print the AST or diagnostics\n  elab    parse and fold like/extend into elaborated types\n  run     parse, elaborate and run the phases: sys.setup, generate,\n          run/extract/check/finalize over the field tree (Table 1,\n          28.3) and the 9.13 generation sub-phases (--seed N for\n          reproducible gen)\n          --ucd-load FILE adds the counts of a coverage database (.ucd) to the\n          run; --ucd-save FILE writes the run's database after the run. Both\n          need set_config(cover, mode, normal) (docs/COVERAGE_DATABASE.md).\n          --solver auto|enumerate|pumpkin selects a constraint solver.\n          Pumpkin requires the solver-pumpkin build feature.\n\n`elab` and `run` check definite type mismatches in methods, field\ninitial values, constraints, on bodies and coverage items/Boolean options. Typed method\nparameters and known local initializer kinds propagate; uncertain types\nstay unchecked. Nested membership, casts, slices, tables, evaluate/new\nbodies, statement values and temporal rule/wait values are traversed.\nKnown list indexes and membership containers/element kinds are checked.\nList containment respects repeated values; set scalar domains remain partial.\nRegistered static fields and qualified call signatures retain declared\nkinds; static bodies are checked in their declaring namespace without me.\nMethod extensions inherit omitted annotations; definite signature mismatches\nreport E0225 after composition and template substitution.\nFirst/also/only bodies share ordering and replacement policies, including\nimplicit result slots and suspended calls; ancestor wrappers are retained.\nBare static method calls are an explicit non-goal; a bare name that resolves to a static method on another type reports E0401 with the required qualified form.\nAliases default through their representation with a 64-alias limit.\nKnown variable/assignment/field/parameter/return contexts type evaluate/new;\nqualified calls and indexed targets supply hints without evaluating paths.\nMethod return metadata persists across TCM suspension. Unresolved contexts\nstill require explicit types. General bidirectional inference remains absent.\n\nList min/max/min_index/max_index accept an optional key expression\nwith it bound to each item; has/count/all/all_indices accept one\nboolean item expression with it bound to each item (clause 27).\nand_all/or_all also accept a Boolean item expression.\nfirst/last and their index forms search for a matching item.\nall_different checks optional keys, unique keeps the first item for each raw or projected key,\nand sort returns a stable copy ordered by scalar values or keys.\nsort_by_field uses a named scalar field on each struct item.\nget_indices selects items in the order of their requested indexes.\nKnown list routine arguments are checked for index, item, list and selector kinds.\nresize(size[, filler[, keep_old]]) changes the list in place.\n\nScheduled instance calls retain frames and completed expression values\nacross suspension, including assignments, conditions, arguments, receivers,\nreturns, print parts and loop headers. Scoped evaluate/constructor actions,\nstatic methods and on blocks remain atomic. List callbacks that suspend\nresume at the same item over the same list snapshot. Generation,\ncoverage observation and check/expect failure actions are permanently\natomic: a wait or sync reached there is E0425 (E0228 when written directly\nin a failure action).\nCompute arguments receive declared parameter contexts. Instance event keys\nisolate owners across bare/dotted/alias spellings; emission receivers and\nhooks/coverage process once. Rule monitors and failure actions belong to each\ncreated instance, including later allocations. Event paths, indexed ones\nincluded, bind where an attempt starts; rules follow a rebound reference.\n\nTemporal rules and waits retain sampled proposition and repeat-bound\nvalues. Temporal change/rise/fall sample Boolean, integer and enumeral\nexpressions; general event-specific timelines remain incomplete.\n\nThe native HDL bridge transports signed 32-bit values with hdl_get/hdl_set;\nsimple_port reads and writes also carry packed MVL vectors (up to 256 bits\nthrough the shipped bridge, protocol ceiling 1024) after a CAPS negotiation. Startup/commands/finish have bounded handshakes and E0408\nerrors. E1647_XEZIM_TIMEOUT_MS sets the deadline (1..300000; default 30000).\nE1647_XEZIM_WAVE=1 enables optional waveform instrumentation. The explicit\nxezim profile does not qualify general e/HDL event ordering.\n\n`run --coverage` prints the coverage groups' buckets and grades after\nthe run (clause 14). Collection starts disabled: enable it with\nset_config(cover, mode, normal). Mode off pauses collection; count_only\nalso collects counts. max_int_buckets accepts 0..65536 before sampling.\nset_config(print, radix, dec|hex|bin) sets the print action's integer\nradix; set_config(memory, gc_threshold, N) is validated and recorded.\nOther configuration categories/options report E0419.\ncovers.set_per_inst_for_struct, set_unicov_hier and\nset_cross_instance_collection configure per-unit splits, report labels and\ncross-instance aggregates; covers.get_top_size_items(n) lists the largest\nitems (docs/RUNTIME_CONFIG.md).\nCover groups support per_unit_instance, group/basic/derived when filters,\nand instance_no_collect with inst bound to the containing unit.\nIntegral ranges accept bucket widths and hit goals; at_least defaults\ncan be configured before sampling. set_config_max raises either numeric\ndefault. Range goals override item/group/global defaults. Zero-goal buckets are ungraded; named enumeral ranges use declaration order. Real ranges accept finite constant bounds.\nBasic-item ignore/illegal predicates exclude values and fully excluded\nbuckets. Instance variants use inst in per-unit groups. Illegal values\nreport after check hooks unless check_illegal_immediately is TRUE.\nCross/transition options run over earlier basic or derived item sources.\nSource order/names/arity are checked; expanded tuples have a 65536 scalar\ncomponent limit. Scalar derived ignore/illegal predicates also bind\nprev_<source> for transitions. Instance variants bind inst. Finite tuple\nclassification uses interval proofs and range splitting, with a 65536\nscalar-domain work limit per item refresh.\nCoverage derived names and range labels accept grouped/concatenated string\nliterals with runtime escape decoding. Supported initialized plain integer/\nstring const fields resolve in names/ranges/goals/weights after composition;\ncyclic or unsupported dependencies report E0224 when used by schemas.\nAliases and known int/uint widths (1..127 or star) resolve when initializers\nalready fit; runtime direct-operand precision shares the representation lookup.\nGeneral storage narrowing, unresolved widths and enums remain gaps.\nInvalid derived names report E0224.\nComposite predicates, general wide classification and full typing remain gaps.\n\nSimple ports joined by keep bind(p, q) or do_bind_unit() share one value:\nthe set's single hdl_path() if it has one, else an interpreter-held value\nwritten to every member. Two different hdl_path()s in one bound set, or an\nevent port bound to a simple port, report E0427. Bound event ports occur\nonce per sampled edge.\n\n`hdl_load(file, top)` uses the platform default simulator. A third\nstring argument selects a backend by name.\n\n`import x;` members, including those nested in when members, resolve to\n`x.e` next to the importing file; imported declarations are spliced before\nthe importing file's own and each file loads once. Missing imports report\nE0205, cyclic imports E0226 and chains deeper than 64 files E0227.";

/// Parse `source` and splice in the files it imports through the shared
/// loader (`e1647::imports`): `import a;` → `a.e` beside the importing
/// file, including imports nested in `when` members. Imported
/// declarations precede the importing file's own, mirroring Specman's
/// load order; each file loads once. Unresolvable (E0205), cyclic (E0226)
/// and too deep (E0227) imports report diagnostics, no silent drops.
/// Also returns the program's one binding model (TS-01), which the
/// well-formedness pass read and elaboration takes over.
/// The file a diagnostic renders under: the declaring file of a repeated
/// type, otherwise the entry file.
fn file_of<'a>(
    duplicates: &'a [(e1647::diagnostic::Diagnostic, String)],
    diagnostic: &e1647::diagnostic::Diagnostic,
    entry: &'a str,
) -> &'a str {
    duplicates
        .iter()
        .find(|(duplicate, _)| duplicate == diagnostic)
        .map_or(entry, |(_, file)| file)
}

fn parse_with_imports(
    path: &str,
    source: &str,
) -> (e1647::parser::ParseResult, e1647::resolve::ResolveModel) {
    let loaded = e1647::imports::load(path, source, |importer, candidate| {
        let candidate = std::path::Path::new(importer)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""))
            .join(candidate);
        let text = fs::read_to_string(&candidate).ok()?;
        Some((candidate.to_string_lossy().into_owned(), text))
    });
    let names = e1647::resolve::ResolveModel::from_loaded(&loaded);
    // Spans carry no file name in the flat ParseResult, so imported files'
    // diagnostics render under the entry file's path (a known limitation),
    // except E0201, which the model attributes (see `file_of`).
    let mut diagnostics: Vec<_> = loaded
        .diagnostics
        .into_iter()
        .map(|entry| entry.diagnostic)
        .collect();
    // The well-formedness pass runs once over the MERGED declaration set
    // so cross-file references (imports) resolve.
    diagnostics.extend(e1647::check::check_declarations_with(
        &loaded.declarations,
        &names,
    ));
    let result = e1647::parser::ParseResult {
        declarations: loaded.declarations,
        diagnostics,
    };
    (result, names)
}

/// The coverage database files named by `--ucd-load` and `--ucd-save`.
struct UcdFiles {
    load: Option<String>,
    save: Option<String>,
}

fn run(
    command: &str,
    path: &str,
    seed: u64,
    coverage_flag: bool,
    solver: Solver,
    ucd_files: UcdFiles,
) -> ExitCode {
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("Cannot read {path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    match command {
        "tokens" => match e1647::lexer::tokenize(&source) {
            Ok(tokens) => {
                for token in tokens {
                    println!(
                        "{}:{}  {:?}",
                        token.start.line, token.start.column, token.kind
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Lexical error: {err}");
                ExitCode::FAILURE
            }
        },
        "parse" => {
            let (result, names) = parse_with_imports(path, &source);
            let duplicates = names.duplicate_type_files();
            for diagnostic in &result.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            if result.diagnostics.is_empty() {
                for declaration in &result.declarations {
                    println!("{declaration:#?}");
                }
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "elab" => {
            let (result, names) = parse_with_imports(path, &source);
            let duplicates = names.duplicate_type_files();
            for diagnostic in &result.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            let elaborated = e1647::elab::elaborate_with(&result.declarations, names);
            for diagnostic in &elaborated.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            // The conservative type check over the composed method
            // bodies (definite mismatches only — see src/typing.rs).
            let type_diagnostics = e1647::typing::check_types(&elaborated);
            for diagnostic in &type_diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            if result.diagnostics.is_empty()
                && elaborated.diagnostics.is_empty()
                && type_diagnostics.is_empty()
            {
                for elaborated_type in &elaborated.types {
                    print_elaborated_type(elaborated_type);
                }
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "run" => {
            let (result, names) = parse_with_imports(path, &source);
            let duplicates = names.duplicate_type_files();
            for diagnostic in &result.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            if !result.diagnostics.is_empty() {
                return ExitCode::FAILURE;
            }
            let elaborated = e1647::elab::elaborate_with(&result.declarations, names);
            for diagnostic in &elaborated.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            if !elaborated.diagnostics.is_empty() {
                return ExitCode::FAILURE;
            }
            // The conservative type check gates the run like the
            // well-formedness pass: a definite mismatch would misbehave
            // at run time, so it fails the invocation before the phases
            // start.
            let type_diagnostics = e1647::typing::check_types(&elaborated);
            for diagnostic in &type_diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            if !type_diagnostics.is_empty() {
                return ExitCode::FAILURE;
            }
            let show_coverage = coverage_flag;
            let mut ucd = e1647::interp::UcdRun {
                load: None,
                save: ucd_files.save,
            };
            if let Some(file) = &ucd_files.load {
                match e1647::coverage::ucd::read_file(file) {
                    Ok(database) => ucd.load = Some(database),
                    Err(error) => {
                        eprintln!("error[{}]: {}", error.code, error.message);
                        return ExitCode::FAILURE;
                    }
                }
            }
            let outcome = e1647::interp::run_with_ucd(&elaborated, seed, &solver, &ucd);
            for diagnostic in &outcome.diagnostics {
                eprintln!(
                    "{}:{}",
                    file_of(&duplicates, diagnostic, path),
                    diagnostic.render()
                );
            }
            print!("{}", outcome.output);
            if show_coverage {
                print_coverage(&outcome.coverage);
            }
            if outcome.diagnostics.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => {
            eprintln!("Unknown command: {command}. Supported: tokens, parse, elab, run");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if matches!(command.as_str(), "--help" | "-h") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let mut seed: u64 = 1;
    let mut solver = Solver::Auto;
    let mut show_coverage = false;
    let mut ucd_files = UcdFiles {
        load: None,
        save: None,
    };
    let mut path: Option<String> = None;
    while let Some(arg) = args.next() {
        if arg == "--coverage" {
            show_coverage = true;
        } else if arg == "--seed" {
            let Some(value) = args.next() else {
                eprintln!("--seed requires a value");
                return ExitCode::FAILURE;
            };
            match value.parse() {
                Ok(parsed) => seed = parsed,
                Err(_) => {
                    eprintln!("invalid seed: {value}");
                    return ExitCode::FAILURE;
                }
            }
        } else if let Some(value) = arg.strip_prefix("--seed=") {
            match value.parse() {
                Ok(parsed) => seed = parsed,
                Err(_) => {
                    eprintln!("invalid seed: {value}");
                    return ExitCode::FAILURE;
                }
            }
        } else if matches!(arg.split('=').next(), Some("--ucd-load" | "--ucd-save")) {
            let flag = if arg.starts_with("--ucd-load") {
                "--ucd-load"
            } else {
                "--ucd-save"
            };
            if command != "run" {
                eprintln!("{flag} is available only with run");
                return ExitCode::FAILURE;
            }
            let Some(value) = arg
                .split_once('=')
                .map(|(_, value)| value.to_owned())
                .or_else(|| args.next())
            else {
                eprintln!("{flag} requires a file name");
                return ExitCode::FAILURE;
            };
            if value.is_empty() {
                eprintln!("{flag} requires a file name");
                return ExitCode::FAILURE;
            }
            if flag == "--ucd-load" {
                ucd_files.load = Some(value);
            } else {
                ucd_files.save = Some(value);
            }
        } else if arg == "--solver" || arg.starts_with("--solver=") {
            if command != "run" {
                eprintln!("--solver is available only with run");
                return ExitCode::FAILURE;
            }
            let Some(value) = arg
                .strip_prefix("--solver=")
                .map(str::to_owned)
                .or_else(|| args.next())
            else {
                eprintln!("--solver requires a value");
                return ExitCode::FAILURE;
            };
            match value.parse::<Solver>() {
                Ok(parsed) if parsed.is_available() => solver = parsed,
                Ok(_) => {
                    eprintln!("the pumpkin solver requires the solver-pumpkin build feature");
                    return ExitCode::FAILURE;
                }
                Err(message) => {
                    eprintln!("invalid solver '{value}': {message}");
                    return ExitCode::FAILURE;
                }
            }
        } else if path.is_none() {
            path = Some(arg);
        } else {
            eprintln!("Too many arguments");
            return ExitCode::FAILURE;
        }
    }
    let Some(path) = path else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    run(&command, &path, seed, show_coverage, solver, ucd_files)
}

fn render_type(ty: &e1647::ast::TypeExpr) -> String {
    use e1647::ast::{Expr, TypeExpr};
    match ty {
        TypeExpr::Scalar { base, width, .. } => match width.as_deref() {
            Some(Expr::IntLiteral { text, .. }) => format!("{}(bits: {text})", base.name()),
            Some(_) => format!("{}(bits: <expr>)", base.name()),
            None => base.name().to_owned(),
        },
        TypeExpr::List { element, key, .. } => match key {
            Some(_) => format!("list (key: <expr>) of {}", render_type(element)),
            None => format!("list of {}", render_type(element)),
        },
        TypeExpr::Named { name, .. } => name.clone(),
        TypeExpr::WhenQualified { value, base, .. } => {
            format!("{value} {}", render_type(base))
        }
        TypeExpr::InlineEnum { names, .. } => format!("[{}]", names.join(", ")),
        TypeExpr::Formal { name, .. } => format!("<{name}>"),
        // A width-qualified formal and a value actual are template
        // shapes (8.5.4, 8.5.2); they render compactly.
        TypeExpr::FormalWidth { name, width, .. } => {
            format!("{name}(bits: {})", e1647::ast::render_expr_compact(width))
        }
        TypeExpr::Value { expr, .. } => e1647::ast::render_expr_compact(expr),
        TypeExpr::TemplateRef { name, args, .. } => {
            let args = args.iter().map(render_type).collect::<Vec<_>>().join(", ");
            format!("{name} of {args}")
        }
        // The `typeof()` placeholders render compactly (5.9); the
        // elaborated view shows the resolved type instead.
        TypeExpr::TypeOf { expr, .. } => {
            format!("typeof({})", e1647::ast::render_expr_compact(expr))
        }
        TypeExpr::TypeOfItem { expr, .. } => {
            format!("typeof_item({})", e1647::ast::render_expr_compact(expr))
        }
    }
}

fn print_method(method: &e1647::ast::MethodDecl, indent: &str) {
    let params = method
        .params
        .iter()
        .map(|param| match &param.ty {
            Some(ty) => format!("{}: {}", param.name, render_type(ty)),
            None => param.name.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let modifier = match method.modifier {
        Some(e1647::ast::MethodModifier::Also) => " is also",
        Some(e1647::ast::MethodModifier::First) => " is first",
        Some(e1647::ast::MethodModifier::Only) => " is only",
        None => "",
    };
    match &method.return_type {
        Some(return_type) => println!(
            "{indent}method {name}({params}): {ret}{modifier} ({} statements)",
            method.body.len(),
            name = method.name,
            ret = render_type(return_type),
        ),
        None => println!(
            "{indent}method {name}({params}){modifier} ({} statements)",
            method.body.len(),
            name = method.name,
        ),
    }
}

fn print_members(members: &[e1647::ast::Member], indent: &str) {
    use e1647::ast::{Expr, Member, PortDirection};
    for member in members {
        match member {
            Member::Field(field) => {
                println!("{indent}field {}: {}", field.name, render_type(&field.ty));
            }
            Member::Cover(cover) => {
                println!(
                    "{indent}cover {} ({} items, line {})",
                    if cover.name.is_empty() {
                        "<expr>"
                    } else {
                        &cover.name
                    },
                    cover.items.len(),
                    cover.span.0.line
                );
            }
            Member::Port(port) => {
                let direction = match port.direction {
                    PortDirection::In => "in",
                    PortDirection::Out => "out",
                    PortDirection::Inout => "inout",
                };
                println!(
                    "{indent}port {}: {} simple_port of {}",
                    port.name,
                    direction,
                    render_type(&port.element)
                );
            }
            Member::Event(event) => {
                println!("{indent}event {} (line {})", event.name, event.span.0.line)
            }
            Member::On(on) => {
                println!(
                    "{indent}on {} ({} statements, line {})",
                    on.path.join("."),
                    on.body.len(),
                    on.span.0.line
                );
            }
            Member::Expect(expect) => println!(
                "{indent}{} ({} else statements, line {})",
                match expect.kind {
                    e1647::ast::ExpectKind::Expect => "expect",
                    e1647::ast::ExpectKind::Assume => "assume",
                },
                expect.else_body.len(),
                expect.span.0.line
            ),
            Member::Import { names, .. } => {
                println!("{indent}import {}", names.join(", "));
            }
            Member::Define { name, .. } => println!("{indent}define {name}"),
            Member::Macro(macro_decl) => println!(
                "{indent}macro <{}{}> ({} body tokens, line {})",
                macro_decl.name,
                macro_decl
                    .category
                    .as_ref()
                    .map(|category| format!("'{category}"))
                    .unwrap_or_default(),
                macro_decl.body.len(),
                macro_decl.span.0.line
            ),
            Member::Constraint(constraint) => println!(
                "{indent}keep{} (line {})",
                if constraint.is_soft { " soft" } else { "" },
                constraint.span.0.line
            ),
            Member::Method(method) => print_method(method, indent),
            Member::When(when) => {
                let modifiers = when
                    .modifiers
                    .iter()
                    .map(|modifier| match &modifier.id {
                        Some((id, _)) => format!("{}'{id}", modifier.value),
                        None => modifier.value.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("{indent}when {modifiers}");
                print_members(&when.members, &format!("{indent}  "));
            }
            Member::Enumeral(enumeral) => match &enumeral.value {
                Some(Expr::IntLiteral { text, .. }) => {
                    println!("{indent}enumeral {} = {text}", enumeral.name)
                }
                Some(_) => println!("{indent}enumeral {} = <expr>", enumeral.name),
                None => println!("{indent}enumeral {}", enumeral.name),
            },
        }
    }
}

fn print_elaborated_type(elaborated_type: &e1647::elab::ElaboratedType) {
    use e1647::ast::{DeclarationKind, Expr};
    let kind = match elaborated_type.kind {
        DeclarationKind::Struct => "struct",
        DeclarationKind::Unit => "unit",
        DeclarationKind::Type => "type",
        DeclarationKind::Extend => "extend",
        DeclarationKind::Interface => "interface",
        DeclarationKind::NumericType => "numeric_type",
        DeclarationKind::MethodType => "method_type",
        // An annotation type produces no elaborated type view (its
        // attachments record in the clause 35.4 registry); this arm is
        // defensive for the shared printer.
        DeclarationKind::Annotation { .. } => "annotation",
    };
    match &elaborated_type.base {
        Some(base) => println!("{kind} {} like {base}", elaborated_type.name),
        None => println!("{kind} {}", elaborated_type.name),
    }
    // Clause 6.13: an interface lists its inherited interfaces; a
    // struct/unit lists the interfaces its `implementing` clauses
    // composed (like-chain bases and extends included).
    if !elaborated_type.interface_bases.is_empty() {
        println!("  like {}", elaborated_type.interface_bases.join(", "));
    }
    if !elaborated_type.implements.is_empty() {
        println!("  implementing {}", elaborated_type.implements.join(", "));
    }
    for enumeral in &elaborated_type.enumerals {
        match &enumeral.value {
            Some(Expr::IntLiteral { text, .. }) => {
                println!("  enumeral {} = {text}", enumeral.name)
            }
            Some(_) => println!("  enumeral {} = <expr>", enumeral.name),
            None => println!("  enumeral {}", enumeral.name),
        }
    }
    for field in &elaborated_type.fields {
        println!("  field {}: {}", field.name, render_type(&field.ty));
    }
    // The recorded unit attribute constraints (7.3.4 pack_options,
    // 7.3.5 per_inst_cover) print with their value as written.
    for (field, attribute, value) in &elaborated_type.unit_attributes {
        println!("  attribute {field}.{attribute} = {value}");
    }
    for constraint in &elaborated_type.constraints {
        println!(
            "  keep{} (line {})",
            if constraint.is_soft { " soft" } else { "" },
            constraint.span.0.line
        );
    }
    for method in &elaborated_type.methods {
        print_method(method, "  ");
    }
    for when in &elaborated_type.whens {
        let modifiers = when
            .modifiers
            .iter()
            .map(|modifier| match &modifier.id {
                Some((id, _)) => format!("{}'{id}", modifier.value),
                None => modifier.value.clone(),
            })
            .collect::<Vec<_>>()
            .join(" ");
        println!("  when {modifiers}");
        print_members(&when.members, "    ");
    }
}

/// Print the collected coverage (clause 14) after a `run --coverage`:
/// per group, the sample count and grade; per item, its buckets with
/// hits against goals.
fn print_coverage(coverage: &[e1647::coverage::TypeCoverage]) {
    let mut printed = false;
    for entry in coverage {
        if entry.groups.is_empty() && entry.cross_instance.is_empty() {
            continue;
        }
        println!("coverage for {}:", entry.type_name);
        for group in &entry.groups {
            if let Some(path) = &group.unit_instance {
                println!("  unit instance {path}:");
            }
            let grade = match group.grade() {
                Some(grade) => format!("{:.0}%", grade * 100.0),
                None => "no grade".to_owned(),
            };
            println!(
                "  cover {} ({}): {} samples, grade {grade}",
                group.name,
                group.event_path.clone().unwrap_or_else(|| "?".to_owned()),
                group.samples
            );
            for item in &group.items {
                let covered = item
                    .buckets
                    .iter()
                    .filter(|bucket| bucket.goal > 0 && bucket.hits >= bucket.goal)
                    .count();
                let note = item
                    .note
                    .map(|note| format!(" [note: {note}]"))
                    .unwrap_or_default();
                println!(
                    "    item {}: {covered}/{} buckets, {} samples, {} ungradeable{note}",
                    item.name,
                    item.graded_bucket_count(),
                    item.samples,
                    item.ungradeable_hits
                );
                // 14.4.2: per_instance items list their instances
                // (name = item==bucket); unsampled ones are holes.
                for instance in group
                    .instances()
                    .into_iter()
                    .filter(|instance| instance.name.starts_with(&format!("{}==", item.name)))
                {
                    let hole = if instance.is_hole() { " [hole]" } else { "" };
                    let grade = if instance.goal == 0 {
                        "no goal".to_owned()
                    } else {
                        format!("grade {:.0}%", instance.grade() * 100.0)
                    };
                    println!(
                        "      instance {}: {}/{} hits, {grade}{hole}",
                        instance.name, instance.hits, instance.goal,
                    );
                }
                print_buckets(&item.buckets);
            }
            // Derived items (14.4/14.5): crosses and transitions.
            for derived in &group.derived {
                let grade = match derived.grade() {
                    Some(grade) => format!("{:.0}%", grade * 100.0),
                    None => "no grade".to_owned(),
                };
                println!(
                    "    derived {}: {} samples, {} combinations, goal={}, weight={}, grade {grade}",
                    derived.name,
                    derived.samples,
                    derived.combos.len(),
                    derived.goal,
                    derived.weight
                );
                for (combo, hits) in &derived.combos {
                    println!("      {combo}: {hits} hits");
                }
            }
        }
        // covers.set_cross_instance_collection() aggregates: report
        // views over matching unit instances, outside every grade.
        for aggregate in &entry.cross_instance {
            let item = &aggregate.item;
            let covered = item
                .buckets
                .iter()
                .filter(|bucket| bucket.goal > 0 && bucket.hits >= bucket.goal)
                .count();
            let grade = match item.grade() {
                Some(grade) => format!("{:.0}%", grade * 100.0),
                None => "no grade".to_owned(),
            };
            println!(
                "  cross-instance {}.{} over \"{}\" ({} instances): {covered}/{} buckets, {} samples, grade {grade}",
                aggregate.group,
                item.name,
                aggregate.pattern,
                aggregate.instances.len(),
                item.graded_bucket_count(),
                item.samples
            );
            print_buckets(&item.buckets);
        }
        printed = true;
    }
    if !printed {
        println!("coverage: no cover groups declared");
    }
}

/// Print an item's buckets with hits against goals.
fn print_buckets(buckets: &[e1647::coverage::CoverBucket]) {
    for bucket in buckets {
        let (lo, hi) = bucket.bounds_text();
        let intervals = bucket.interval_texts();
        let range_text = if intervals.len() > 1 {
            let parts: Vec<_> = intervals
                .iter()
                .map(|(lo, hi)| {
                    if lo == hi {
                        lo.to_string()
                    } else {
                        format!("{lo}..{hi}")
                    }
                })
                .collect();
            format!("[{}]", parts.join(", "))
        } else if lo == hi {
            lo
        } else {
            let end = if bucket.upper_inclusive() { ']' } else { ')' };
            format!("[{lo}..{hi}{end}")
        };
        let label = if bucket.label.is_empty() {
            String::new()
        } else {
            format!(" \"{}\"", bucket.label)
        };
        println!(
            "      {range_text}{label}: {}/{} hits",
            bucket.hits, bucket.goal
        );
    }
}
