//! The conservative per-expression type check over the elaborated
//! types — the first stage of the type system the STATUS page lists as
//! missing ("full type checking and name resolution"). This is **not**
//! a full type system: it infers only what a fail-open reading of an
//! expression can pin down, and it reports only *definite* mismatches —
//! anything inferable-but-uncertain stays `Unknown` and every rule
//! stays silent. No false positives by construction: a construct the
//! checker cannot pin down produces no diagnostic anywhere downstream.
//!
//! What it checks:
//! - assignment / `var` init / argument passing / `return` value
//!   against a known target type — a definite value kind against a
//!   definite target kind it cannot be (E0220);
//! - a member (field or method) that does not exist on a known
//!   receiver type with no `when` views (when-only members exist
//!   conditionally, so a type with `when` views stays silent — E0221);
//! - indexing a definitely non-list value (E0222);
//! - an operator applied to definitely incompatible operand kinds
//!   (string against a number, an object in arithmetic — E0223),
//!   including invalid list-index and membership operand kinds;
//! - an event path naming no declared event (E0740), a bare enumerand
//!   that several types declare where nothing supplies a type (E0741),
//!   and an event declared twice without `is only` (E0742).
//!
//! Declared parameter kinds are visible in their method bodies, and
//! `var x := expression` keeps an inferable initializer kind (clause 18).
//! Homogeneous list literals and equal-kind ternary branches propagate
//! kinds; ambiguous expressions and untyped parameters stay unknown.
//! Scalar/list aliases resolve with a recursion bound; custom numeric
//! dispatch remains outside this lattice.
//!
//! The pass walks methods, field init values, `keep` constraints,
//! `on` bodies and coverage item expressions, including synthesized
//! `when` views. Effective Boolean coverage filters, visibility and
//! ignore/illegal predicates use their owner/source/unit binding scopes.
//! Define kinds and composite inputs remain unknown; other option types
//! are not checked here. Structural option syntax and unit scopes are
//! checked during elaboration;
//! `table`/`table_row` receivers and constructs the checker cannot pin
//! down also stay unchecked. The pass
//! runs over composed types (post `like`/`extend` fold), so extended
//! members are visible. Nested value operands, scoped evaluate/new bodies,
//! statement value children and temporal rule/wait values are traversed.
//! Explicit evaluate, slice and table-test results retain known kinds;
//! qualified static field/call signatures retain declared kinds. Static
//! bodies have a declaring namespace without a me receiver and are checked
//! once from their registries. Omitted extension annotations inherit from
//! their declaration. Known declaration, assignment, field, parameter and
//! return contexts type untyped evaluate/new bodies; calls and expression
//! bodies establish their own scoped hints. Materialized templates retain
//! object kinds and concatenation flattens list operands. Cast results,
//! unresolved contexts/statics remain conservative. Retained type-position
//! widths, keys and value/typeof arguments are traversed in their scopes;
//! definite non-integer widths report E0223. Expressions already eliminated
//! by elaboration are not reconstructed. Known list indexes require
//! integer/enum kinds; membership
//! validates known containers and scalar/list element compatibility (4.11.6).
//! Explicit is-a bindings retain kinds on proven Boolean guard paths,
//! including lazy operands, branches and loops. Ambiguous joins/rebindings
//! lose their kinds; arbitrary flow-sensitive narrowing is not performed.
//! The built-in set kind retains no scalar-domain information; full
//! set/numeric domain rules still need further work.
//!
//! Every value use is bound through [`crate::resolve::uses`], which
//! follows the runtime's frame: a local stays bound after its block, so a
//! use that a declaration may or may not have reached has no definite kind
//! unless every candidate agrees. [`bind_value_uses`] returns the bindings.
//!
//! ## Diagnostic codes
//!
//! - `E0220` a definite value stored into a definite target it cannot
//!   be (assignment, `var` init, argument, `return`)
//! - `E0221` a member that does not exist on a known, when-less
//!   receiver type
//! - `E0222` indexing a definitely non-list value
//! - `E0223` an operator on definitely incompatible operand kinds
//! - `E0741` a shared enumerand where nothing supplies a type
//! - `E0745` a value, method or `Type::` qualifier that nothing declares
//!   (uses that cannot be proven unknown are left to run time: subtype
//!   members, unknown receivers, template bodies, predefined names)
//! - `E0746` an instance member in a static body, or a static field or
//!   method reached through an instance

use crate::ast::{DeclarationKind, Expr, MethodDecl, ScalarBase, Stmt, TypeExpr, UnaryOp};
use crate::diagnostic::Diagnostic;
use crate::elab::{Elaborated, ElaboratedType};
use crate::resolve::uses::{self, Frame, UseTable, UseTarget};
use crate::resolve::{BindingId, BindingKind, Namespace};
use std::collections::{BTreeMap, BTreeSet};

/// The bindings an `is a` guard proves for a name, with their kind.
type Proofs = BTreeMap<String, (Vec<BindingId>, Ty)>;

/// Explicit is-a bindings guaranteed on a Boolean outcome. Possible writes
/// are retained separately: a later conditional binding can replace an earlier
/// one even when its result does not guarantee a particular kind.
#[derive(Default)]
struct GuardFacts {
    yes: Proofs,
    no: Proofs,
    writes: BTreeSet<String>,
}

fn after_guard(earlier: &Proofs, later: &Proofs, writes: &BTreeSet<String>) -> Proofs {
    earlier
        .iter()
        .filter(|(name, _)| !writes.contains(*name))
        .chain(later.iter())
        .map(|(name, proof)| (name.clone(), proof.clone()))
        .collect()
}

fn common_bindings(left: &Proofs, right: &Proofs) -> Proofs {
    left.iter()
        .filter_map(|(name, (bindings, kind))| {
            let (others, other_kind) = right.get(name)?;
            if other_kind != kind {
                return None;
            }
            let mut bindings = bindings.clone();
            bindings.extend(
                others
                    .iter()
                    .filter(|id| !bindings.contains(id))
                    .copied()
                    .collect::<Vec<_>>(),
            );
            Some((name.clone(), (bindings, kind.clone())))
        })
        .collect()
}

/// The conservative type lattice. `Unknown` carries no opinion and
/// makes every rule about it silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    Unknown,
    Void,
    Bool,
    Int,
    Real,
    Str,
    /// A nine-state vector of the given width (LANG-29): a based literal
    /// with a logic letter, a slice or concatenation of vectors. It reads
    /// as a number where an integer is accepted, but keeps its width for
    /// the bitwise operators and concatenation.
    Mvl(usize),
    /// An enumerand of the named enumeral type; numerically it
    /// coerces to an integer.
    Enum(String),
    /// A list of the element kind (the element may be `Unknown`).
    List(Box<Ty>),
    /// The built-in set representation; its scalar domain is not tracked.
    Set,
    /// A struct/unit/interface value (the name is the canonical
    /// composed name; a template instance names the instance).
    Object(String),
    /// A clause 33 resource-sharing handle.
    Sync,
    /// An `instance_iterator` handle.
    Iterator,
}

impl Ty {
    /// Render for the diagnostic message.
    fn name(&self) -> String {
        match self {
            Ty::Unknown => "unknown".to_owned(),
            Ty::Void => "NULL".to_owned(),
            Ty::Bool => "bool".to_owned(),
            Ty::Int => "int".to_owned(),
            Ty::Real => "real".to_owned(),
            Ty::Str => "string".to_owned(),
            Ty::Mvl(width) => format!("MVL vector ({width} bits)"),
            Ty::Enum(type_name) => type_name.clone(),
            Ty::List(element) => format!("list of {}", element.name()),
            Ty::Set => "set".to_owned(),
            Ty::Object(name) => name.clone(),
            Ty::Sync => "resource-sharing object".to_owned(),
            Ty::Iterator => "instance_iterator".to_owned(),
        }
    }
}

/// Whether a type carries an opinion: a definite kind, only the NULL
/// reference (which unifies with object kinds), or no opinion.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Opinion {
    Yes,
    Null,
    No,
}

fn opinion(ty: &Ty) -> Opinion {
    match ty {
        Ty::Unknown => Opinion::No,
        Ty::Void => Opinion::Null,
        _ => Opinion::Yes,
    }
}

fn has_opinion(ty: &Ty) -> bool {
    matches!(opinion(ty), Opinion::Yes | Opinion::Null)
}

/// The numeric family: enumerals coerce to integers, integers promote
/// to reals (the 5.6.3 precision contexts).
fn numeric(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Real | Ty::Enum(_) | Ty::Mvl(_))
}

/// A kind shared by both alternatives. An unknown or differing kind
/// stays unknown: this is declaration inference, not union typing.
fn shared_kind(left: Ty, right: Ty) -> Ty {
    if left == right { left } else { Ty::Unknown }
}

/// Whether `value` may be stored into `target`. `Unknown` on either
/// side is compatible by definition (no opinion); NULL unifies with
/// object kinds (the null reference); the numeric family mixes.
fn compatible(
    value: &Ty,
    target: &Ty,
    types: &[ElaboratedType],
    names: &crate::resolve::ResolveModel,
) -> bool {
    if !has_opinion(value) || !has_opinion(target) {
        return true;
    }
    if matches!(value, Ty::Void) || matches!(target, Ty::Void) {
        // The null reference unifies with object kinds only; NULL into
        // a scalar target stays the mismatch below.
        return matches!(
            (value, target),
            (Ty::Void, Ty::Object(_)) | (Ty::Object(_), Ty::Void)
        );
    }
    match (value, target) {
        (a, b) if a == b => true,
        (a, b) if numeric(a) && numeric(b) => true,
        (Ty::List(a), Ty::List(b)) => compatible(a, b, types, names),
        (Ty::Object(value_name), Ty::Object(target_name)) => {
            object_assignable(value_name, target_name, types, names)
        }
        _ => false,
    }
}

/// Whether a value of struct `value_name` is assignable to a slot of
/// struct `target_name`: the same type, the target in the value's
/// `like` chain or implemented interfaces, or an interface-typed
/// target whose implementing struct is the value's type (6.13).
fn object_assignable(
    value_name: &str,
    target_name: &str,
    types: &[ElaboratedType],
    names: &crate::resolve::ResolveModel,
) -> bool {
    if value_name == target_name {
        return true;
    }
    let find = |name: &str| types.get(names.composed_type_index(name)?);
    // Walk up from the value: the target as the value itself, a like
    // ancestor, or an implemented interface.
    let mut chain = value_name.to_owned();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(current) = find(&chain) {
        if current.name == target_name || current.implements.iter().any(|i| i == target_name) {
            return true;
        }
        match &current.base {
            Some(base) if seen.insert(chain.clone()) => chain = base.clone(),
            _ => break,
        }
    }
    // The reverse: the value is an ancestor of the target (assignment
    // of a base-typed value into a derived-typed slot is not legal,
    // but the checker treats the like relation symmetrically — the
    // runtime's binding rules are the authority; this keeps the
    // checker from arguing where the runtime would accept a cast).
    let mut chain = target_name.to_owned();
    let mut seen = std::collections::BTreeSet::new();
    while let Some(current) = find(&chain) {
        if current.name == value_name || current.implements.iter().any(|i| i == value_name) {
            return true;
        }
        match &current.base {
            Some(base) if seen.insert(chain.clone()) => chain = base.clone(),
            _ => break,
        }
    }
    false
}

/// The 2019 clause 33 sync type names — the `new` construction and
/// type positions map them to the sync value kind.
fn sync_type(name: &str) -> bool {
    matches!(name, "semaphore" | "rdv_semaphore" | "locker")
}

/// The predefined members the runtime accepts on any instance without a
/// per-type declaration: the 7.4 any_unit queries, 23's `hdl_path()`,
/// the 9.7.3 port attributes and the 7.3.4/7.3.5 unit attributes. The
/// unknown-member rule stays silent for them (they resolve at
/// elaboration or in the runtime's predefined dispatch).
const PREDEFINED_MEMBERS: &[&str] = &[
    "e_path",
    "get_children",
    "get_ports",
    "get_ports_recursively",
    "hdl_path",
    "delayed",
    "edge",
    "pack_options",
    "per_inst_cover",
    // The objection methods; the interpreter routes them to the builtin
    // table whatever the receiver.
    "raise_objection",
    "drop_objection",
    // `rerun()` (28.3.5.1) on any struct and `do_bind_unit()` (9.13.5),
    // dispatched by the runtime's predefined-method fallback (LANG-14).
    "rerun",
    "do_bind_unit",
];

/// Names the language predefines, or this implementation reads by
/// spelling, that need no declaration here. A use of one stays unreported
/// (TS-11): whether it is valid cannot be proven from the declarations.
const UNMODELLED_PREDEFINED: &[&str] = &[
    "it",
    "index",
    "result",
    "sys",
    "global",
    "specman",
    "session",
    "simulator",
    "coverage",
    "rf_manager",
    "files",
    "packing",
    "covers",
    "driver",
    "prev",
    // Message verbosity and tags.
    "NONE",
    "FULL",
    "NORMAL",
    "ALL",
    "MAX_LONGINT",
    "MIN_LONGINT",
    "MAX_LONGUINT",
];

/// Predefined routines and any-struct or any-unit methods of the language
/// that this implementation may not provide. A bare call of one stays
/// unreported, since the program can be valid; running it reports the
/// gap.
const UNMODELLED_ROUTINES: &[&str] = &[
    // arithmetic
    "min",
    "max",
    "abs",
    "ipow",
    "isqrt",
    "ilog2",
    "ilog10",
    "odd",
    "even",
    "div_round_up",
    // real
    "floor",
    "ceil",
    "round",
    "log",
    "log10",
    "exp",
    "pow",
    "sqrt",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "sinh",
    "cosh",
    "tanh",
    // bitwise
    "bitwise_and",
    "bitwise_or",
    "bitwise_xor",
    "bitwise_nand",
    "bitwise_nor",
    "bitwise_xnor",
    // string
    "appendf",
    "bin",
    "dec",
    "hex",
    "oct",
    "quote",
    "str_chop",
    "str_empty",
    "str_exactly",
    "str_insensitive",
    "str_join",
    "str_len",
    "str_lower",
    "str_match",
    "str_pad",
    "str_replace",
    "str_split",
    "str_split_all",
    "str_sub",
    "str_upper",
    "to_string",
    // output
    "print",
    "report",
    "warning",
    "dut_errorf",
    // system
    "date_time",
    "get_symbol",
    "output_from",
    "output_from_check",
    "quit",
    "run_test",
    "shell",
    "spawn",
    "spawn_check",
    "system",
    "get_timescale",
    // structs
    "init",
    "run",
    "check",
    "copy",
    "do_print",
    "print_line",
    "do_pack",
    "do_unpack",
    "unpack",
    "setup",
    "extract",
    "finalize",
    "elaborate",
    "connect_pointers",
    "connect_ports",
    "check_ports",
    "pre_generate",
    "post_generate",
    "deep_compare",
    "deep_compare_physical",
    // units
    "full_name",
    "get_unit",
    "get_parent_unit",
    "get_enclosing_unit",
    "try_enclosing_unit",
    "get_all_units",
];

/// The typed form of a program (TS-02, first part): the inferred kind of
/// each expression in each composed body, and the kinds inferred for
/// parameters declared without a type.
#[derive(Debug, Clone, Default)]
pub struct TypedProgram {
    exprs: BTreeMap<(Option<String>, usize, usize), Ty>,
    parameters: CallKinds,
}

impl TypedProgram {
    /// The kind of the expression at `span` in `receiver`'s copy of its
    /// body; `None` if the pass does not walk it.
    pub fn kind(&self, receiver: Option<&str>, span: crate::ast::Span) -> Option<&Ty> {
        self.exprs
            .get(&(receiver.map(str::to_owned), span.0.byte, span.1.byte))
    }

    /// Every typed expression as `(receiver, start byte, end byte, kind)`.
    pub fn kinds(&self) -> impl Iterator<Item = (Option<&str>, usize, usize, &Ty)> {
        self.exprs
            .iter()
            .map(|((receiver, start, end), kind)| (receiver.as_deref(), *start, *end, kind))
    }

    /// The kind every call supplies to an untyped parameter of methods
    /// named `method`, when they agree.
    pub fn parameter(&self, method: &str, position: usize) -> Option<&Ty> {
        self.parameters
            .get(&(method.to_owned(), position))
            .filter(|kind| **kind != Ty::Unknown)
    }
}

/// The argument kind at each position of the calls of each method name.
/// Dispatch keeps the name, so a join over the name covers every override.
type CallKinds = BTreeMap<(String, usize), Ty>;

/// The statement/expression checker for one method body.
struct TypeChecker<'a> {
    elaborated: &'a Elaborated,
    /// A static method/on block has an owner namespace but no me receiver.
    static_context: Option<&'a str>,
    /// Scoped contextual result kind for evaluate/new. Calls and expression
    /// bodies establish their own contexts instead of inheriting this hint.
    expected_kind: Option<Ty>,
    types: &'a [ElaboratedType],
    /// The program's shared binding model (TS-01): composed `type`
    /// enumerands resolve through it. A bare enumerand declared by more
    /// than one enumerated type is ambiguous and names no single type.
    names: &'a crate::resolve::ResolveModel,
    /// The running body's locals, under the runtime's lifetime rules.
    frame: Frame,
    /// Every value use bound so far (TS-01).
    uses: UseTable,
    /// The kind of each local binding of the current body.
    kinds: BTreeMap<BindingId, Ty>,
    /// Declared types of typed locals, for the width check on store
    /// (LANG-29).
    declared: BTreeMap<BindingId, TypeExpr>,
    /// The generated item's type and `it` binding inside `do .. keeping`.
    item_scope: Option<(&'a str, BindingId)>,
    /// Inside `new with { .. }` of an object whose type is not known.
    unknown_receiver: bool,
    /// The receiver outside `new with { .. }`. Whether such a body can
    /// name its members is not settled, so they are not reported.
    outer_receiver: Option<&'a str>,
    /// Inside a `keep bind(..)` or a list key, whose names are read by
    /// spelling.
    by_spelling: bool,
    /// The predefined attribute values the running constraint compares
    /// against (7.3.4, 7.3.5, 9.7.3).
    attribute_words: &'static [&'static str],
    /// Kinds of untyped parameters taken from the previous pass's calls.
    seeds: CallKinds,
    /// The argument kinds this pass's calls supply.
    calls: CallKinds,
    /// Method names called on a receiver of unknown type.
    open_calls: BTreeSet<String>,
    /// The parameters this body takes from `seeds`, by binding.
    seeded: BTreeMap<BindingId, (String, usize)>,
    /// Seeded parameters the body stores another kind into: nothing fixes
    /// the kind of an untyped local.
    reassigned: BTreeSet<(String, usize)>,
    typed: BTreeMap<(Option<String>, usize, usize), Ty>,
    /// The owner of the static field initializer being checked, which the
    /// runtime evaluates with no receiver and no bare static names.
    initializing: Option<&'a str>,
    /// A first walk of a loop body, made to learn which locals a later
    /// iteration can see; it records nothing.
    dry_run: bool,
    /// Append-only during traversal so nested expressions can report all
    /// possible binding writes, including repeated writes of the same name.
    binding_writes: Vec<String>,
    /// The enclosing method's return type.
    return_ty: Option<&'a TypeExpr>,
    /// The enclosing composed type (the `me`/`self` receiver).
    me_type: Option<&'a str>,
    /// Span of the declaration or statement whose temporal expression is
    /// being traversed: event paths carry no span of their own.
    event_span: Option<crate::ast::Span>,
    diagnostics: Vec<Diagnostic>,
    /// Runtime lookup resolves defines before locals and fields.
    defines: &'a BTreeMap<String, Expr>,
}

impl<'a> TypeChecker<'a> {
    fn new(elaborated: &'a Elaborated) -> Self {
        let types = &elaborated.types;
        let defines = &elaborated.defines;
        let names = &*elaborated.names;
        Self {
            elaborated,
            static_context: None,
            expected_kind: None,
            types,
            names,
            frame: Frame::default(),
            uses: UseTable::new(names),
            kinds: BTreeMap::new(),
            declared: BTreeMap::new(),
            item_scope: None,
            unknown_receiver: false,
            outer_receiver: None,
            by_spelling: false,
            attribute_words: &[],
            seeds: CallKinds::new(),
            calls: CallKinds::new(),
            open_calls: BTreeSet::new(),
            seeded: BTreeMap::new(),
            reassigned: BTreeSet::new(),
            typed: BTreeMap::new(),
            initializing: None,
            dry_run: false,
            binding_writes: Vec::new(),
            return_ty: None,
            me_type: None,
            event_span: None,
            diagnostics: Vec::new(),
            defines,
        }
    }

    fn error(&self, code: &'static str, message: String, span: crate::ast::Span) -> Diagnostic {
        Diagnostic::new(code, message, span.0, span.1)
    }

    /// Report once per source span: inherited and `when`-view copies of a
    /// member are traversed again.
    fn report_once(&mut self, code: &'static str, message: String, span: crate::ast::Span) {
        let diagnostic = self.error(code, message, span);
        let seen = self.diagnostics.iter().any(|earlier| {
            earlier.code == code
                && (earlier.start, earlier.end) == (diagnostic.start, diagnostic.end)
        });
        if !seen {
            self.diagnostics.push(diagnostic);
        }
    }

    /// The top of a composed type's `like`/`when` base chain.
    fn base_root<'s>(&'s self, name: &'s str) -> &'s str {
        let mut current = name;
        for _ in 0..self.types.len() {
            match self.find_type(current).and_then(|ty| ty.base.as_deref()) {
                Some(base) => current = base,
                None => break,
            }
        }
        current
    }

    /// Whether `event` names an event or event port of `owner` or of any
    /// type sharing its base chain. Sibling subtypes are accepted, because
    /// which view is active is a run-time fact (E0413).
    fn family_has_event(&self, owner: &str, event: &str) -> bool {
        let root = self.base_root(owner);
        self.types
            .iter()
            .filter(|ty| self.base_root(&ty.name) == root)
            .any(|ty| {
                let namespace = crate::resolve::Namespace::Event;
                self.names
                    .composed_member_index(&ty.name, namespace, event)
                    .is_some()
                    // `emit <cover group>` samples a group whose event has
                    // no declaration of its own.
                    || ty.covers.iter().any(|group| group.name == event)
                    // The `name: event` field spelling is accepted too.
                    || self.field_of(ty, event).is_some_and(|field| {
                        matches!(&field.ty, TypeExpr::Named { name, .. } if name == "event")
                    })
                    || self
                        .names
                        .composed_port_index(&ty.name, event)
                        .and_then(|position| ty.ports.get(position))
                        .is_some_and(|port| port.is_event)
                    || self
                        .names
                        .composed_static_index(&ty.name, namespace, event)
                        .is_some()
            })
    }

    /// `E0740`: an event path that names no declared event. A receiver
    /// whose type is not statically known stays unchecked, as do HDL (`$`)
    /// paths, `global` paths and the predefined every-cycle events.
    fn check_event_path(&mut self, path: &[String], span: crate::ast::Span) {
        let joined = path.join(".");
        if joined.contains('$')
            || joined == "cycle"
            || joined.starts_with("global.")
            || crate::interp::is_every_cycle_event(&joined)
        {
            return;
        }
        let Some((event, receivers)) = path.split_last() else {
            return;
        };
        // A dotted path reads its root as a value.
        let root_kind = receivers.first().map(|root| match root.split_once("::") {
            Some((type_name, member)) => {
                let target = match self.names.composed_static_binding(type_name, member) {
                    Some(id) => UseTarget::Resolved(id),
                    None => UseTarget::Unresolved(uses::NO_MEMBER),
                };
                self.record(root, span, target);
                Ty::Unknown
            }
            None => self.use_value(root, span),
        });
        if let Some((type_name, member)) = event.split_once("::") {
            if receivers.is_empty()
                && self.find_type(type_name).is_some()
                && !self.family_has_event(type_name, member)
            {
                let message = format!("unknown event '{type_name}::{member}'");
                self.report_once("E0740", message, span);
            }
            return;
        }
        let Some(mut owner) = self.me_type.or(self.static_context).map(str::to_owned) else {
            return;
        };
        for (position, segment) in receivers.iter().enumerate() {
            if position == 0 && segment == "me" {
                continue;
            }
            if position == 0 && segment == "sys" {
                owner = segment.clone();
                continue;
            }
            let local = (position == 0 && self.frame.get(segment).is_some())
                .then(|| root_kind.clone())
                .flatten();
            let next = match local {
                Some(Ty::Object(name)) => Some(name),
                Some(_) => None,
                None => self
                    .find_type(&owner)
                    .and_then(|ty| self.field_of(ty, segment))
                    .and_then(|field| match self.type_of(&field.ty) {
                        Ty::Object(name) => Some(name),
                        _ => None,
                    }),
            };
            match next {
                Some(name) => owner = name,
                None => return,
            }
        }
        if self.find_type(&owner).is_some() && !self.family_has_event(&owner, event) {
            let message = format!("unknown event '{event}' in '{owner}'");
            self.report_once("E0740", message, span);
        }
    }

    /// [`Self::check_event_path`] for an event written as an expression
    /// (a TCM sampling event or an `emit` target).
    fn check_event_expr(&mut self, expr: &Expr, span: crate::ast::Span) {
        let mut path = Vec::new();
        if event_segments(expr, &mut path) {
            self.check_event_path(&path, span);
        }
    }

    fn check_on_events(&mut self, on: &crate::ast::OnDecl) {
        match &on.type_qualified {
            Some(type_name) => {
                if let Some(event) = on.path.last() {
                    self.check_event_path(&[format!("{type_name}::{event}")], on.span);
                }
            }
            None => {
                if let [event] = on.path.as_slice() {
                    let target = self.event_target(event);
                    self.record(event, on.span, target);
                }
                self.check_event_path(&on.path, on.span);
            }
        }
    }

    fn is_ambiguous_enumerand(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Paren { expr, .. } => self.is_ambiguous_enumerand(expr),
            Expr::Ident { name, .. } => self.names.is_enumerand_ambiguous(name),
            _ => false,
        }
    }

    /// `E0741`: a bare enumerand that several enumerated types declare,
    /// written where nothing supplies a type.
    fn check_untyped_enumerand(&mut self, expr: &Expr) {
        let mut inner = expr;
        while let Expr::Paren { expr, .. } = inner {
            inner = expr;
        }
        let Expr::Ident { name, span } = inner else {
            return;
        };
        if !self.names.is_enumerand_ambiguous(name) {
            return;
        }
        // Only a use that binds to the enumerands themselves has no type.
        let enumerands = self.names.composed_enumerand_bindings(name);
        if self.lookup(name).0 != UseTarget::Ambiguous(enumerands) {
            return;
        }
        let candidates: Vec<String> = self
            .names
            .composed_enumerand_owners(name)
            .map(|owner| {
                let declared = self
                    .find_type(owner)
                    .and_then(|ty| ty.enumerals.get(self.names.enumerand_ordinal(owner, name)?));
                match declared {
                    Some(entry) => {
                        let at = entry.name_span.0;
                        format!("'{owner}' (line {}, column {})", at.line, at.column)
                    }
                    None => format!("'{owner}'"),
                }
            })
            .collect();
        let message = format!(
            "ambiguous enumerated value '{name}': declared by {}; use a typed variable or field",
            candidates.join(" and ")
        );
        self.report_once("E0741", message, *span);
    }

    /// The kind of an expression another walk reports on.
    fn infer_quietly(&mut self, expr: &Expr) -> Ty {
        let reported = self.diagnostics.len();
        let writes = self.binding_writes.len();
        let kind = self.infer_with_hint(None, expr);
        self.diagnostics.truncate(reported);
        self.binding_writes.truncate(writes);
        kind
    }

    fn check_untyped_set(&mut self, set: &crate::ast::InSetExpr) {
        use crate::ast::InSetExpr;
        match set {
            InSetExpr::Items(items) => {
                for item in items {
                    self.check_untyped_enumerand(item);
                }
            }
            // One bound gives the other its type, as at run time.
            InSetExpr::Range(low, high) => {
                if self.is_ambiguous_enumerand(low) && self.is_ambiguous_enumerand(high) {
                    self.check_untyped_enumerand(low);
                } else {
                    let low_kind = self.infer_quietly(low);
                    let high_kind = self.infer_quietly(high);
                    self.supply_enum(low, &high_kind);
                    self.supply_enum(high, &low_kind);
                }
            }
            InSetExpr::Union(parts) => {
                for part in parts {
                    self.check_untyped_set(part);
                }
            }
            InSetExpr::Expr(_) => {}
        }
    }

    /// The type a context gives a bare enumerand that several types
    /// declare: bind the use to that declaration, as the runtime does.
    fn supply_enum(&mut self, expr: &Expr, kind: &Ty) {
        match (expr, kind) {
            (Expr::Paren { expr, .. }, _) => self.supply_enum(expr, kind),
            (
                Expr::Ternary {
                    then_expr,
                    else_expr,
                    ..
                },
                _,
            ) => {
                self.supply_enum(then_expr, kind);
                self.supply_enum(else_expr, kind);
            }
            (Expr::ListConcat { items, .. }, Ty::List(element)) => {
                for item in items {
                    self.supply_enum(item, element);
                }
            }
            (Expr::Ident { name, span }, Ty::Enum(type_name)) if !self.dry_run => {
                if !self.names.is_enumerand_ambiguous(name) {
                    return;
                }
                let binding = self
                    .names
                    .composed_enumerand_owners(name)
                    .zip(self.names.composed_enumerand_bindings(name))
                    .find(|(owner, _)| owner == type_name)
                    .map(|(_, id)| id);
                if let Some(id) = binding {
                    let receiver = self.receiver();
                    self.uses.supply_enumerand(receiver, name, *span, id);
                }
            }
            _ => {}
        }
    }

    /// The declared type of an assignment target or list receiver, where
    /// it is known statically: a local, a field, or an element of either.
    fn declared_type(&mut self, expr: &Expr) -> Option<TypeExpr> {
        match expr {
            Expr::Ident { name, .. } => match self.frame.get(name) {
                Some(slot) if slot.definite => {
                    let mut types = slot.bindings.iter().map(|id| self.declared.get(id));
                    let first = types.next()??;
                    types.all(|ty| ty == Some(first)).then(|| first.clone())
                }
                Some(_) => None,
                None => self.field_type(self.me_type?, name),
            },
            Expr::Paren { expr, .. } => self.declared_type(expr),
            Expr::MemberAccess { object, name, .. } => {
                // The object was already inferred and reported once.
                let reported = self.diagnostics.len();
                let object_ty = self.infer(object);
                self.diagnostics.truncate(reported);
                let Ty::Object(type_name) = object_ty else {
                    return None;
                };
                self.field_type(&type_name, name)
            }
            Expr::Index { base, .. } => {
                let base = self.declared_type(base)?;
                match self.unaliased(&base) {
                    TypeExpr::List { element, .. } => Some((**element).clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn field_type(&self, type_name: &str, field: &str) -> Option<TypeExpr> {
        self.field_of(self.find_type(type_name)?, field)
            .map(|entry| entry.ty.clone())
    }

    fn unaliased<'t>(&'t self, mut ty: &'t TypeExpr) -> &'t TypeExpr {
        for _ in 0..64 {
            let TypeExpr::Named { name, .. } = ty else {
                break;
            };
            match self
                .find_type(name)
                .filter(|declared| declared.kind == DeclarationKind::Type)
                .and_then(|declared| declared.underlying.as_ref())
            {
                Some(underlying) => ty = underlying,
                None => break,
            }
        }
        ty
    }

    /// Width on store (LANG-29), static part: a vector literal that cannot
    /// fit the declared slot, also inside a list literal.
    fn check_store_width(&mut self, value: &Expr, target: &TypeExpr) {
        let target = self.unaliased(target).clone();
        match (value, &target) {
            (Expr::Paren { expr, .. }, _) => self.check_store_width(expr, &target),
            (Expr::ListConcat { items, .. }, TypeExpr::List { element, .. }) => {
                for item in items {
                    self.check_store_width(item, element);
                }
            }
            (Expr::BitLiteral { text, span }, TypeExpr::Scalar { base, width, .. }) => {
                if let Ok(crate::numeral::Based::Mvl(vector)) = crate::numeral::parse_based(text)
                    && let Some(crate::numeral::SlotBits::Bits(bits)) =
                        crate::numeral::slot_bits(*base, width.as_deref(), self.defines)
                    && vector.significant_width() > bits
                {
                    self.diagnostics.push(self.error(
                        "E0781",
                        format!(
                            "MVL value {} needs {} bits but the slot holds {bits}; \
                             truncation is not performed",
                            vector.render(),
                            vector.significant_width()
                        ),
                        *span,
                    ));
                }
            }
            _ => {}
        }
    }

    /// The composed type whose copy of a body is being checked.
    fn receiver(&self) -> Option<&'a str> {
        self.me_type.or(self.static_context)
    }

    /// Start a body: the runtime gives each one an empty frame.
    fn new_frame(&mut self) {
        self.frame = Frame::default();
        self.kinds.clear();
        self.declared.clear();
    }

    fn record(&mut self, name: &str, span: crate::ast::Span, target: UseTarget) {
        if !self.dry_run {
            let receiver = self.receiver();
            self.uses.record(receiver, name, span, target);
        }
    }

    /// `E0745`: a value or method name that nothing declares (TS-11), or
    /// `E0746` when it is an instance member used in a static body. Uses
    /// whose meaning is not statically known were given another reason
    /// and are not reported.
    fn report_unresolved(&mut self, namespace: &str, name: &str, span: crate::ast::Span) {
        if self.dry_run
            || self.by_spelling
            || self.attribute_words.contains(&name)
            || self
                .outer_receiver
                .is_some_and(|owner| self.has_instance_member(owner, name))
            || name.contains('$')
            || UNMODELLED_PREDEFINED.contains(&name)
            || (namespace == "method" && UNMODELLED_ROUTINES.contains(&name))
            || self.find_type(name).is_some()
            || self.receiver().is_some_and(|ty| self.names.is_template(ty))
        {
            return;
        }
        if self.me_type.is_none()
            && let Some(owner) = self.static_context.or(self.initializing)
            && self.has_instance_member(owner, name)
        {
            let message = format!(
                "instance {namespace} '{name}' of '{owner}' cannot be used in a static context: \
                 there is no instance (clause 17.2.2)"
            );
            self.report_once("E0746", message, span);
            return;
        }
        let scope = match self.receiver() {
            Some(owner) => format!("'{owner}'"),
            None => "a static initializer".to_owned(),
        };
        let searched = if namespace == "method" {
            "no method, method port or predefined routine"
        } else {
            "no local, field, static, enumerand, define or predefined name"
        };
        let message = format!("unresolved {namespace} '{name}' in {scope}: {searched} declares it");
        self.report_once("E0745", message, span);
    }

    /// Whether `owner` declares a field, method or port that needs an
    /// instance.
    fn has_instance_member(&self, owner: &str, name: &str) -> bool {
        self.find_type(owner).is_some_and(|ty| {
            self.field_of(ty, name)
                .is_some_and(|field| !field.is_static)
                || self
                    .methods_from(ty, name)
                    .iter()
                    .any(|method| !method.is_static)
                || self.names.composed_port_index(&ty.name, name).is_some()
        })
    }

    /// `E0746`: a static field or method reached through an instance. The
    /// runtime has no such member on the instance.
    fn check_static_through_instance(
        &mut self,
        object_ty: &Ty,
        name: &str,
        span: crate::ast::Span,
    ) {
        let Ty::Object(type_name) = object_ty else {
            return;
        };
        let Some(ty) = self.find_type(type_name) else {
            return;
        };
        let field = self.field_of(ty, name);
        let methods = self.methods_from(ty, name);
        if field.is_some_and(|field| !field.is_static)
            || methods.iter().any(|method| !method.is_static)
            || self.subtype_declares_instance_member(type_name, name)
        {
            return;
        }
        // `Type::member` names the type that declares it (E0307), which
        // for an inherited static is a `like` base of the receiver.
        let namespace = if field.is_some() {
            Namespace::Value
        } else {
            Namespace::Method
        };
        let mut owner = Some(ty.name.as_str());
        for _ in 0..self.types.len() {
            let Some(current) = owner else {
                break;
            };
            if self
                .names
                .composed_static_index(current, namespace, name)
                .is_some()
            {
                break;
            }
            owner = self.find_type(current).and_then(|ty| ty.base.as_deref());
        }
        let Some(owner) = owner else {
            return;
        };
        let kind = if field.is_some() { "field" } else { "method" };
        let message = format!(
            "static {kind} '{name}' is accessed through an instance of '{type_name}'; \
             write '{owner}::{name}' (clause 4.17.4)"
        );
        self.report_once("E0746", message, span);
    }

    /// `E0745` for `Type::member` where no type of that name exists. A
    /// member the type does not declare is `E0307`.
    fn check_qualifier(&mut self, type_name: &str, span: crate::ast::Span) {
        if self.dry_run
            || self.find_type(type_name).is_some()
            || self.elaborated.static_fields.contains_key(type_name)
            || self.elaborated.static_methods.contains_key(type_name)
            || self.names.is_template(type_name)
            || crate::builtins::is_builtin_type(type_name)
            || crate::builtins::is_builtin_unit(type_name)
            || crate::builtins::is_builtin_base(type_name)
        {
            return;
        }
        let message = format!("unresolved type '{type_name}': no type of that name is declared");
        self.report_once("E0745", message, span);
    }

    /// Declare a local whose declaration has run.
    fn bind_local(&mut self, name: &str, span: crate::ast::Span, ty: Ty) -> BindingId {
        let id = self.uses.declared(name, span);
        self.kinds.insert(id, ty);
        self.declared.remove(&id);
        self.frame.define(name, id);
        id
    }

    fn predefined(&mut self, name: &str) -> UseTarget {
        UseTarget::Resolved(self.uses.predefined(BindingKind::Predefined, name))
    }

    /// Bind a value use and return the binding's kind.
    fn use_value(&mut self, name: &str, span: crate::ast::Span) -> Ty {
        let (target, kind) = self.lookup(name);
        if target == UseTarget::Unresolved(uses::UNKNOWN_NAME) {
            self.report_unresolved("value", name, span);
        }
        self.record(name, span, target);
        kind
    }

    /// The coverage options' implicit instance unit.
    fn bind_inst(&mut self, unit: &str) {
        let id = self.uses.predefined(BindingKind::Predefined, "inst");
        self.kinds.insert(id, Ty::Object(unit.to_owned()));
        self.declared.remove(&id);
        self.frame.define("inst", id);
    }

    /// The binding `name` has as a value here, in the order the runtime
    /// searches.
    fn lookup(&mut self, name: &str) -> (UseTarget, Ty) {
        if name == "me" || name == "self" {
            let kind = match self.me_type {
                Some(type_name) => Ty::Object(type_name.to_owned()),
                None => Ty::Unknown,
            };
            return (self.predefined("me"), kind);
        }
        if let Some(port) = name.strip_suffix('$') {
            let binding = self
                .me_type
                .and_then(|owner| self.names.composed_port_binding(owner, port));
            let target = match binding {
                Some(id) => UseTarget::Resolved(id),
                None => UseTarget::Unresolved(uses::HDL_ACCESS),
            };
            return (target, Ty::Unknown);
        }
        // `$0`-`$N`, the string-match captures (clause 4.12).
        if crate::string_match::capture_variable(name).is_some() {
            return (self.predefined(name), Ty::Str);
        }
        if let Some(expr) = self.defines.get(name) {
            let kind = match crate::elab::eval_const_expr(expr, &BTreeMap::new(), self.defines, 0) {
                Some(crate::elab::Const::Int(_)) => Ty::Int,
                Some(crate::elab::Const::Real(_)) => Ty::Real,
                Some(crate::elab::Const::Bool(_)) => Ty::Bool,
                Some(crate::elab::Const::Str(_)) => Ty::Str,
                _ => Ty::Unknown,
            };
            let id = self.uses.predefined(BindingKind::Define, name);
            return (UseTarget::Resolved(id), kind);
        }
        if name == "TEST_DONE" || crate::interp::predefined_constant(name).is_some() {
            return (self.predefined(name), Ty::Int);
        }
        if name == "NULL" {
            return (self.predefined(name), Ty::Void);
        }
        // `do .. keeping`: the item and its fields come before the frame.
        if let Some((item, it)) = self.item_scope {
            if name == "it" {
                return (UseTarget::Resolved(it), Ty::Object(item.to_owned()));
            }
            if let Some((id, kind)) = self.field_binding(item, name) {
                return (UseTarget::Resolved(id), kind);
            }
        }
        let Some(slot) = self.frame.get(name).cloned() else {
            return self.lookup_member(name);
        };
        let mut kinds = slot
            .bindings
            .iter()
            .map(|id| self.kinds.get(id).cloned().unwrap_or(Ty::Unknown));
        let first = kinds.next().unwrap_or(Ty::Unknown);
        let mut kind = kinds.fold(first, shared_kind);
        let mut bindings = slot.bindings;
        if !slot.definite {
            // The declaration may not have run: a member or enumerand of
            // the same name is then what the runtime reads.
            let (member, member_kind) = self.lookup_member(name);
            match member {
                UseTarget::Resolved(id) => bindings.push(id),
                UseTarget::Ambiguous(ids) => bindings.extend(ids),
                UseTarget::Unresolved(_) => {}
            }
            kind = shared_kind(kind, member_kind);
        }
        let target = match bindings.as_slice() {
            [only] => UseTarget::Resolved(*only),
            _ => UseTarget::Ambiguous(bindings),
        };
        (target, kind)
    }

    fn field_binding(&self, owner: &str, name: &str) -> Option<(BindingId, Ty)> {
        let field = self.field_of(self.find_type(owner)?, name)?;
        let id = self
            .names
            .composed_member_binding(owner, Namespace::Value, name)?;
        Some((id, self.type_of(&field.ty)))
    }

    /// A bare name no local supplies: a field, static, port or enumerand.
    fn lookup_member(&mut self, name: &str) -> (UseTarget, Ty) {
        if let Some((id, kind)) = self
            .me_type
            .and_then(|owner| self.field_binding(owner, name))
        {
            return (UseTarget::Resolved(id), kind);
        }
        if let Some(mut owner) = self.receiver() {
            for _ in 0..64 {
                if let Some(kind) = self.static_field(owner, name)
                    && let Some(id) = self.names.composed_static_binding(owner, name)
                {
                    return (UseTarget::Resolved(id), kind);
                }
                match self.find_type(owner).and_then(|ty| ty.base.as_deref()) {
                    Some(base) => owner = base,
                    None => break,
                }
            }
        }
        if let Some(id) = self
            .me_type
            .and_then(|owner| self.names.composed_port_binding(owner, name))
        {
            return (UseTarget::Resolved(id), Ty::Unknown);
        }
        // `sys`, the `files`, `packing` and `covers` pseudo objects and
        // the wildcard.
        let in_sequence = self.me_type.is_some_and(|owner| {
            self.elaborated
                .sequences
                .iter()
                .any(|sequence| sequence.name == owner)
        });
        if name == "sys" && self.find_type(name).is_some() {
            return (self.predefined(name), Ty::Object(name.to_owned()));
        }
        if matches!(name, "sys" | "files" | "packing" | "covers" | "*")
            || (name == "driver" && in_sequence)
        {
            return (self.predefined(name), Ty::Unknown);
        }
        let in_subtype = self
            .me_type
            .is_some_and(|owner| self.subtype_declares_member(owner, name));
        let mut enumerands = self.names.composed_enumerand_bindings(name);
        if !enumerands.is_empty() {
            let kind = match self.names.enumerand_type_name(name) {
                Some(type_name) if !in_subtype => Ty::Enum(type_name.to_owned()),
                _ => Ty::Unknown,
            };
            let target = if enumerands.len() == 1 {
                UseTarget::Resolved(enumerands.remove(0))
            } else {
                UseTarget::Ambiguous(enumerands)
            };
            return (target, kind);
        }
        if in_subtype {
            return (UseTarget::Unresolved(uses::SUBTYPE_ONLY), Ty::Unknown);
        }
        if let Some((ty, field)) = self.names.inline_enumerand_field(name)
            && let TypeExpr::InlineEnum { span, .. } = &self.types[ty].fields[field].ty
        {
            let id = self.uses.declared(name, *span);
            return (UseTarget::Resolved(id), Ty::Unknown);
        }
        // The predefined message levels and check effects, which a
        // declared enumerand of the same name shadows.
        if matches!(name, "LOW" | "MEDIUM" | "HIGH") || crate::interp::is_check_effect(name) {
            return (self.predefined(name), Ty::Unknown);
        }
        let in_template = self
            .me_type
            .is_some_and(|owner| self.names.is_template(owner));
        let reason = if in_template {
            uses::TEMPLATE_BODY
        } else if self.unknown_receiver {
            uses::UNKNOWN_RECEIVER
        } else {
            uses::UNKNOWN_NAME
        };
        (UseTarget::Unresolved(reason), Ty::Unknown)
    }

    /// A coverage item with no expression samples the field it names.
    fn bind_item_field(&mut self, name: &str, span: crate::ast::Span) {
        let binding = self
            .me_type
            .and_then(|owner| self.field_binding(owner, name));
        let target = match binding {
            Some((id, _)) => UseTarget::Resolved(id),
            None => UseTarget::Unresolved(uses::NO_ITEM_FIELD),
        };
        self.record(name, span, target);
    }

    /// Bind each name in the value of a `key = value` option. Option
    /// names, member names, type names and the words of `name` and `radix`
    /// are not value uses.
    fn bind_option_values(
        &mut self,
        item: Option<&crate::ast::CoverItemDecl>,
        tokens: &[crate::lexer::Token],
    ) {
        use crate::lexer::TokenKind;
        let punct = |index: usize| match tokens.get(index).map(|token| &token.kind) {
            Some(TokenKind::Punctuation(text)) => text.as_str(),
            _ => "",
        };
        let word = |index: usize| match tokens.get(index).map(|token| &token.kind) {
            Some(TokenKind::Identifier(text) | TokenKind::Keyword(text)) => text.as_str(),
            _ => "",
        };
        let mut key = "";
        let mut depth = 0usize;
        for (index, token) in tokens.iter().enumerate() {
            match punct(index) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "," if depth == 0 => key = "",
                "=" if depth == 0 && key.is_empty() && index > 0 => key = word(index - 1),
                _ => {}
            }
            let TokenKind::Identifier(name) = &token.kind else {
                continue;
            };
            let before = index.checked_sub(1).map_or("", punct);
            let type_name = index.checked_sub(1).map_or("", word) == "is"
                || index.checked_sub(2).map_or("", word) == "is";
            if matches!(key, "" | "per_unit_instance" | "name")
                || before == "."
                || punct(index + 1) == "="
                || punct(index + 1) == "("
                || type_name
            {
                continue;
            }
            // A predicate the type pass parsed keeps its own frame.
            if self.uses.is_bound(name, token.start.byte) {
                continue;
            }
            let span = (token.start, token.end);
            self.new_frame();
            if let Some(item) = item
                && (key.ends_with("ignore") || key.ends_with("illegal"))
            {
                for (source, at) in &item.names {
                    self.bind_local(source, *at, Ty::Unknown);
                }
            }
            if key.starts_with("instance_") {
                self.bind_inst("");
            }
            if key == "radix" {
                let target = self.predefined(name);
                self.record(name, span, target);
            } else {
                self.use_value(name, span);
            }
        }
    }

    /// Bind the uses of an expression the type rules do not cover.
    fn bind_only(&mut self, expr: &Expr) {
        let reported = self.diagnostics.len();
        self.new_frame();
        self.infer(expr);
        // The type rules do not apply here, the name rules do.
        let mut names = self.diagnostics.split_off(reported);
        names.retain(|diagnostic| matches!(diagnostic.code, "E0741" | "E0745" | "E0746"));
        self.diagnostics.append(&mut names);
    }

    /// The routine reads the category (`args[0]`) and option names by
    /// spelling; a value that names nothing else is an option word too.
    /// Returns the positions bound as words.
    fn bind_option_words(&mut self, args: &[Expr]) -> Vec<usize> {
        let mut words = Vec::new();
        for (position, arg) in args.iter().enumerate() {
            if let Expr::Ident { name, span } = arg
                && (position == 0
                    || position % 2 == 1
                    || matches!(self.lookup(name).0, UseTarget::Unresolved(_)))
            {
                let target = self.predefined(name);
                self.record(name, *span, target);
                words.push(position);
            }
        }
        words
    }

    /// Names a constraint reads by spelling: the arguments of `keep bind`
    /// that are not ports, and the value of a unit attribute.
    fn bind_constraint_words(&mut self, constraint: &crate::ast::KeepConstraint) {
        match &constraint.expr {
            Expr::Call { callee, args, .. } if constraint.is_bind => {
                if let Expr::Ident { name, span } = &**callee {
                    let target = self.predefined(name);
                    self.record(name, *span, target);
                }
                for arg in args {
                    if let Expr::Ident { name, span } = arg {
                        let port = self
                            .me_type
                            .and_then(|owner| self.names.composed_port_binding(owner, name));
                        let target = match port {
                            Some(id) => UseTarget::Resolved(id),
                            None => self.predefined(name),
                        };
                        self.record(name, *span, target);
                    }
                }
            }
            Expr::Binary { lhs, rhs, .. } if reads_attribute(lhs) => {
                if let Expr::Ident { name, span } = &**rhs {
                    let target = self.predefined(name);
                    self.record(name, *span, target);
                }
            }
            _ => {}
        }
    }

    /// Run `check` with `it` and `index` bound as the runtime binds them
    /// for one list item, restoring both after.
    fn with_items<R>(
        &mut self,
        span: crate::ast::Span,
        element: Ty,
        check: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let saved = ["it", "index"].map(|name| (name, self.frame.get(name).cloned()));
        self.bind_local("it", span, element);
        self.bind_local("index", span, Ty::Int);
        let result = check(self);
        for (name, slot) in saved {
            self.frame.restore(name, slot);
        }
        result
    }

    /// Apply the bindings a guard proves on the path being entered.
    fn prove(&mut self, proofs: &Proofs) {
        for (name, (bindings, kind)) in proofs {
            for id in bindings {
                self.kinds.insert(*id, kind.clone());
            }
            self.frame.prove(name, bindings);
        }
    }

    /// Check a path that may not run: what it declares may be bound after.
    fn optional_path<R>(&mut self, proofs: &Proofs, check: impl FnOnce(&mut Self) -> R) -> R {
        let skipped = self.frame.clone();
        self.prove(proofs);
        let result = check(self);
        self.frame.join(&skipped);
        result
    }

    /// Check one of two exclusive paths, then the other.
    fn either_path<L, R>(
        &mut self,
        facts: &GuardFacts,
        yes: impl FnOnce(&mut Self) -> L,
        no: impl FnOnce(&mut Self) -> R,
    ) -> (L, R) {
        let entry = self.frame.clone();
        self.prove(&facts.yes);
        let left = yes(self);
        let taken = std::mem::replace(&mut self.frame, entry);
        self.prove(&facts.no);
        let right = no(self);
        self.frame.join(&taken);
        (left, right)
    }

    /// Check a loop body. A later iteration sees the locals an earlier one
    /// declared, so a first walk, keeping nothing but the frame, finds
    /// them.
    fn loop_body(&mut self, walk: impl Fn(&mut Self)) {
        let mut entry = self.frame.clone();
        if !self.dry_run {
            let diagnostics = self.diagnostics.len();
            let writes = self.binding_writes.len();
            self.dry_run = true;
            walk(self);
            self.dry_run = false;
            self.diagnostics.truncate(diagnostics);
            self.binding_writes.truncate(writes);
            entry.join(&self.frame);
            self.frame = entry.clone();
        }
        walk(self);
        self.frame.join(&entry);
    }

    /// Infer each operand once and carry explicit binding proofs through the
    /// runtime's lazy Boolean paths (4.11 and 5.4.4.4). No operand narrowing or
    /// arbitrary Boolean algebra is inferred from an unknown expression.
    fn infer_guard(&mut self, expr: &Expr) -> (Ty, GuardFacts) {
        use crate::ast::BinaryOp;
        match expr {
            Expr::Paren { expr, .. } => self.infer_guard(expr),
            Expr::Unary {
                op: UnaryOp::Not,
                expr,
                span,
            } => {
                let (kind, facts) = self.infer_guard(expr);
                self.check_not_kind(&kind, *span);
                (
                    Ty::Bool,
                    GuardFacts {
                        yes: facts.no,
                        no: facts.yes,
                        writes: facts.writes,
                    },
                )
            }
            Expr::Binary {
                op: op @ (BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::Imply),
                lhs,
                rhs,
                span,
            } => {
                let (left_kind, left) = self.infer_guard(lhs);
                let entry = if *op == BinaryOp::LogicalOr {
                    &left.no
                } else {
                    &left.yes
                };
                let (right_kind, right) = self.optional_path(entry, |this| this.infer_guard(rhs));
                if *op != BinaryOp::Imply {
                    for kind in [&left_kind, &right_kind] {
                        self.check_logical_kind(kind, *span);
                    }
                }
                let rhs_yes = after_guard(entry, &right.yes, &right.writes);
                let rhs_no = after_guard(entry, &right.no, &right.writes);
                let (yes, no) = match op {
                    BinaryOp::LogicalAnd => (rhs_yes, common_bindings(&left.no, &rhs_no)),
                    BinaryOp::LogicalOr => (common_bindings(&left.yes, &rhs_yes), rhs_no),
                    _ => (common_bindings(&left.no, &rhs_yes), rhs_no),
                };
                let writes = left.writes.union(&right.writes).cloned().collect();
                (Ty::Bool, GuardFacts { yes, no, writes })
            }
            _ => {
                let start = self.binding_writes.len();
                let kind = self.infer(expr);
                let writes = self.binding_writes[start..].iter().cloned().collect();
                let mut facts = GuardFacts {
                    writes,
                    ..GuardFacts::default()
                };
                if let Expr::IsA {
                    ty,
                    binding: Some(name),
                    negated: false,
                    ..
                } = expr
                {
                    let id = self.uses.declared(name, expr.span());
                    facts.yes.insert(name.clone(), (vec![id], self.type_of(ty)));
                }
                (kind, facts)
            }
        }
    }

    /// The declared kind of a `me` field.
    fn me_field(&self, name: &str) -> Option<Ty> {
        let type_name = self.me_type?;
        self.field_of(self.find_type(type_name)?, name)
            .map(|field| self.type_of(&field.ty))
    }

    fn find_type(&self, name: &str) -> Option<&'a ElaboratedType> {
        self.types.get(self.names.composed_type_index(name)?)
    }

    /// The field `name` of a composed type, through the binding model.
    fn field_of(&self, ty: &'a ElaboratedType, name: &str) -> Option<&'a crate::ast::Field> {
        let namespace = crate::resolve::Namespace::Value;
        ty.fields.get(
            self.names
                .composed_member_index(&ty.name, namespace, name)?,
        )
    }

    /// The composed methods of `ty` from the first one named `name`.
    fn methods_from(&self, ty: &'a ElaboratedType, name: &str) -> &'a [MethodDecl] {
        let namespace = crate::resolve::Namespace::Method;
        self.names
            .composed_member_index(&ty.name, namespace, name)
            .map_or(&[], |first| &ty.methods[first..])
    }

    /// The declaration of method `name` on `ty`: the unmodified one, else
    /// the first (an extension that precedes the declaration).
    fn declared_method(&self, ty: &'a ElaboratedType, name: &str) -> Option<&'a MethodDecl> {
        self.names
            .composed_prototype_index(&ty.name, name)
            .and_then(|position| ty.methods.get(position))
            .or_else(|| self.methods_from(ty, name).first())
    }

    /// The `method_type` signature a call `port$(args)` through an `out`
    /// method port of `type_name` is checked against (9.13), with the
    /// port and method_type names. A call to an `in` port's `port$` is
    /// the ordinary call of its implementing method, found elsewhere.
    fn out_method_port_signature(
        &self,
        type_name: &str,
        callee: &str,
    ) -> Option<(&'a MethodDecl, &'a str, &'a str)> {
        let port_name = callee.strip_suffix('$')?;
        let ty = self.find_type(type_name)?;
        let port = ty
            .ports
            .get(self.names.composed_port_index(&ty.name, port_name)?)?;
        let info = port.method.as_ref().filter(|info| !info.is_in)?;
        let signature = self.names.method_type(&info.type_name)?;
        Some((signature, port.name.as_str(), info.type_name.as_str()))
    }

    /// The argument count of a call through an `out` method port must
    /// equal the `method_type`'s parameter count (`E0431`, decision).
    fn check_method_port_arity(
        &mut self,
        signature: &MethodDecl,
        port: &str,
        type_name: &str,
        args: &[Expr],
        span: crate::ast::Span,
    ) {
        if signature.params.len() != args.len() {
            self.diagnostics.push(self.error(
                "E0431",
                format!(
                    "method port '{port}' (method_type '{type_name}') expects {} argument(s), got {}",
                    signature.params.len(),
                    args.len()
                ),
                span,
            ));
        }
    }

    /// Walk retained type-position expressions without letting the surrounding
    /// value's expected kind or compile-time bindings leak in/out. Named aliases
    /// are checked at their declaration rather than expanded here.
    fn check_type_expr(&mut self, ty: &TypeExpr) {
        if matches!(
            ty,
            TypeExpr::Named { .. }
                | TypeExpr::Formal { .. }
                | TypeExpr::InlineEnum { .. }
                | TypeExpr::Scalar { width: None, .. }
        ) {
            return;
        }
        let expected = self.expected_kind.take();
        let frame = self.frame.clone();
        let writes = self.binding_writes.len();
        self.check_type_expr_inner(ty, 0);
        self.binding_writes.truncate(writes);
        self.frame = frame;
        self.expected_kind = expected;
    }

    fn check_type_expr_inner(&mut self, ty: &TypeExpr, depth: usize) {
        if depth >= 64 {
            return;
        }
        match ty {
            TypeExpr::Scalar { width, .. } => {
                if let Some(width) = width {
                    self.check_width(width);
                }
            }
            TypeExpr::FormalWidth { width, .. } => self.check_width(width),
            TypeExpr::List { element, key, .. } => {
                self.check_type_expr_inner(element, depth + 1);
                if let Some(key) = key {
                    let item = self.type_of(element);
                    // A bare key names an element field.
                    let outer = std::mem::replace(&mut self.by_spelling, true);
                    self.with_items(key.span(), item, |this| this.infer_with_hint(None, key));
                    self.by_spelling = outer;
                }
            }
            TypeExpr::WhenQualified { base, .. } => self.check_type_expr_inner(base, depth + 1),
            TypeExpr::TemplateRef { args, .. } => {
                for arg in args {
                    self.check_type_expr_inner(arg, depth + 1);
                }
            }
            TypeExpr::Value { expr, .. }
            | TypeExpr::TypeOf { expr, .. }
            | TypeExpr::TypeOfItem { expr, .. } => {
                self.infer_with_hint(None, expr);
            }
            TypeExpr::Named { .. } | TypeExpr::Formal { .. } | TypeExpr::InlineEnum { .. } => {}
        }
    }

    fn check_width(&mut self, width: &Expr) {
        let kind = self.infer_with_hint(Some(Ty::Int), width);
        if has_opinion(&kind) && !matches!(kind, Ty::Int | Ty::Enum(_)) {
            self.diagnostics.push(self.error(
                "E0223",
                format!(
                    "scalar width has kind '{}' — an integer is required",
                    kind.name()
                ),
                width.span(),
            ));
        }
    }

    /// The conservative conversion of a declared type expression.
    fn type_of(&self, ty: &TypeExpr) -> Ty {
        self.type_of_at_depth(ty, 0)
    }

    fn type_of_at_depth(&self, ty: &TypeExpr, depth: usize) -> Ty {
        // Recursive aliases and unusually deep type expressions must
        // stay fail-open instead of overflowing the checker stack.
        if depth >= 64 {
            return Ty::Unknown;
        }
        match ty {
            TypeExpr::Scalar { base, .. } => match base {
                ScalarBase::Bool => Ty::Bool,
                ScalarBase::Real => Ty::Real,
                ScalarBase::String => Ty::Str,
                _ => Ty::Int,
            },
            TypeExpr::List { element, .. } => {
                Ty::List(Box::new(self.type_of_at_depth(element, depth + 1)))
            }
            TypeExpr::Named { name, .. } => {
                if name == "set" {
                    return Ty::Set;
                }
                if sync_type(name) {
                    return Ty::Sync;
                }
                if name == "instance_iterator" {
                    return Ty::Iterator;
                }
                if self.names.is_enumeral_type(name) {
                    // An enumeral type.
                    return Ty::Enum(name.clone());
                }
                if let Some(declared) = self.find_type(name) {
                    if declared.kind == DeclarationKind::NumericType {
                        // Custom numeric operator dispatch is outside
                        // this lattice; do not treat it as an object.
                        return Ty::Unknown;
                    }
                    if let Some(underlying) = &declared.underlying {
                        return self.type_of_at_depth(underlying, depth + 1);
                    }
                }
                Ty::Object(name.clone())
            }
            TypeExpr::TemplateRef { name, args, .. } => {
                let name = crate::ast::template_instance_name(name, args);
                match self.find_type(&name) {
                    Some(ty) if ty.kind != DeclarationKind::NumericType => Ty::Object(name),
                    _ => Ty::Unknown,
                }
            }
            TypeExpr::WhenQualified { value, base, .. } => {
                if let Some(name) = crate::interp::when_view_name(value, base)
                    && self.find_type(&name).is_some()
                {
                    Ty::Object(name)
                } else {
                    self.type_of_at_depth(base, depth + 1)
                }
            }
            TypeExpr::InlineEnum { .. } => Ty::Enum("<inline enumeral list>".to_owned()),
            // Template/formal/typeof spellings stay unchecked (v1).
            _ => Ty::Unknown,
        }
    }

    /// Report a definite mismatch, or nothing when either side has no
    /// opinion.
    fn check_assignable(&mut self, value: &Ty, target: &Ty, span: crate::ast::Span, what: &str) {
        if !compatible(value, target, self.types, self.names) {
            self.diagnostics.push(self.error(
                "E0220",
                format!(
                    "{what}: a value of kind '{}' cannot be stored into '{}'",
                    value.name(),
                    target.name()
                ),
                span,
            ));
        }
    }

    // ----------------------------------------------------------------
    // Statements
    // ----------------------------------------------------------------

    fn check_body(&mut self, body: &[Stmt]) {
        for statement in body {
            self.check_statement(statement);
        }
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::VarDecl {
                name,
                name_span,
                ty,
                init,
                ..
            } => {
                if let Some(ty) = ty {
                    self.check_type_expr(ty);
                } else if let Some(init) = init {
                    self.check_untyped_enumerand(init);
                }
                let declared = ty.as_ref().map(|ty| self.type_of(ty));
                let inferred = if let Some(init) = init {
                    let value = self.infer_with_hint(declared.clone(), init);
                    if let Some(target) = &declared {
                        self.check_assignable(
                            &value,
                            target,
                            init.span(),
                            "variable initialization",
                        );
                    }
                    // NULL alone does not identify the declaration's
                    // reference type; a later assignment cannot narrow it.
                    if value == Ty::Void {
                        Ty::Unknown
                    } else {
                        value
                    }
                } else {
                    Ty::Unknown
                };
                let id = self.bind_local(name, *name_span, declared.unwrap_or(inferred));
                if let Some(ty) = ty {
                    self.declared.insert(id, ty.clone());
                }
                if let (Some(ty), Some(init)) = (ty, init) {
                    self.check_store_width(init, ty);
                }
            }
            Stmt::Assign { target, value, .. } | Stmt::RgfAssign { target, value, .. } => {
                // Resolve the target once while preserving value-before-target
                // diagnostic ordering. Static inference has no runtime effects.
                let before = self.diagnostics.len();
                let target_ty = self.infer(target);
                let target_errors = self.diagnostics.split_off(before);
                let value_ty = self.infer_with_hint(Some(target_ty.clone()), value);
                self.diagnostics.extend(target_errors);
                if let Expr::Ident { name, .. } = target
                    && let Some(slot) = self.frame.get(name)
                {
                    for id in &slot.bindings {
                        if let Some(parameter) = self.seeded.get(id)
                            && value_ty != target_ty
                        {
                            self.reassigned.insert(parameter.clone());
                        }
                    }
                }
                self.check_assignable(&value_ty, &target_ty, value.span(), "assignment");
                if let Some(declared) = self.declared_type(target) {
                    self.check_store_width(value, &declared);
                }
            }
            Stmt::ExprStmt { expr, .. } => {
                if let Expr::Call { callee, args, .. } = expr
                    && matches!(&**callee, Expr::Ident { name, .. }
                        if matches!(name.as_str(), "out" | "outf" | "append"))
                {
                    for arg in args {
                        self.check_untyped_enumerand(arg);
                    }
                }
                self.infer(expr);
            }
            Stmt::Return { value, .. } => {
                let Some(value) = value else {
                    return;
                };
                let hint = self.return_ty.map(|ty| self.type_of(ty));
                let value_ty = self.infer_with_hint(hint, value);
                if let Some(return_ty) = self.return_ty {
                    let target = self.type_of(return_ty);
                    self.check_assignable(&value_ty, &target, value.span(), "return value");
                    self.check_store_width(value, return_ty);
                }
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
                ..
            } => {
                let (_, facts) = self.infer_guard(cond);
                self.either_path(
                    &facts,
                    |this| this.check_body(then_body),
                    |this| {
                        if let Some(else_body) = else_body {
                            this.check_body(else_body);
                        }
                    },
                );
            }
            Stmt::While { cond, body, .. } => self.loop_body(|this| {
                let (_, facts) = this.infer_guard(cond);
                this.optional_path(&facts.yes, |this| this.check_body(body));
            }),
            Stmt::RepeatUntil { body, cond, .. } => self.loop_body(|this| {
                this.check_body(body);
                this.infer(cond);
            }),
            Stmt::Check {
                condition,
                else_body,
                ..
            } => {
                let (_, facts) = self.infer_guard(condition);
                self.optional_path(&facts.no, |this| this.check_body(else_body));
            }
            Stmt::ForEach {
                var,
                index_var,
                list,
                body,
                span,
                ..
            } => {
                let element = match self.infer(list) {
                    Ty::List(element) => *element,
                    _ => Ty::Unknown,
                };
                self.loop_body(|this| {
                    // The default element binding is `it`.
                    this.bind_local(var.as_deref().unwrap_or("it"), *span, element.clone());
                    if let Some(index_var) = index_var {
                        this.bind_local(index_var, *span, Ty::Int);
                    }
                    this.check_body(body);
                });
            }
            Stmt::ForTo {
                var,
                from,
                to,
                body,
                span,
                ..
            } => {
                self.infer(from);
                self.infer(to);
                self.loop_body(|this| {
                    this.bind_local(var, *span, Ty::Int);
                    this.check_body(body);
                });
            }
            Stmt::Case {
                scrutinee,
                arms,
                default,
                ..
            } => {
                self.infer(scrutinee);
                let entry = self.frame.clone();
                let mut ends = Vec::new();
                for (matchers, body) in arms {
                    self.frame = entry.clone();
                    for matcher in matchers {
                        self.infer(matcher);
                    }
                    self.check_body(body);
                    ends.push(std::mem::take(&mut self.frame));
                }
                self.frame = entry;
                if let Some(default) = default {
                    self.check_body(default);
                } else if let Some(end) = ends.pop() {
                    // No arm need match.
                    self.frame.join(&end);
                }
                for end in &ends {
                    self.frame.join(end);
                }
            }
            Stmt::Print { exprs, .. } => {
                for expr in exprs {
                    self.check_untyped_enumerand(expr);
                    self.infer(expr);
                }
            }
            Stmt::Gen { expr, .. } => {
                self.infer(expr);
            }
            Stmt::Wait { cycles, .. } => {
                self.infer(cycles);
            }
            Stmt::Emit { target, span } => {
                let mut bare = target;
                while let Expr::Paren { expr, .. } = bare {
                    bare = expr;
                }
                if matches!(bare, Expr::Ident { .. }) {
                    self.check_event_expr(bare, *span);
                    self.use_event(bare);
                } else {
                    self.infer(target);
                }
            }
            Stmt::Start { call, .. } | Stmt::Compute { call, .. } => {
                self.infer(call);
            }
            Stmt::WaitTemporal { te, span } => {
                self.event_span = Some(*span);
                self.check_temporal(te);
            }
            Stmt::Sync { te, span } => {
                if let Some(te) = te {
                    self.event_span = Some(*span);
                    self.check_temporal(te);
                }
            }
            Stmt::SeqDo {
                item,
                keeping,
                span,
            } => {
                if let Ty::Object(owner) = self.use_value(item, *span)
                    && !keeping.is_empty()
                    && let Some(ty) = self.find_type(&owner)
                {
                    // The interpreter's keeping scope: `it` is the item,
                    // a bare item field names the item's field, and the
                    // `do`'s own scope (body locals, `me` and its fields)
                    // stays visible underneath for generation inputs.
                    let entry = self.frame.clone();
                    let it = self.uses.declared("it", *span);
                    self.item_scope = Some((&ty.name, it));
                    for constraint in keeping {
                        let kind = self.infer(&constraint.expr);
                        self.check_assignable(
                            &kind,
                            &Ty::Bool,
                            constraint.span,
                            "keeping constraint",
                        );
                    }
                    self.item_scope = None;
                    self.frame = entry;
                }
            }
            Stmt::StopRun { .. } | Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    // ----------------------------------------------------------------
    // Expressions
    // ----------------------------------------------------------------

    fn infer_with_hint(&mut self, hint: Option<Ty>, expr: &Expr) -> Ty {
        let saved = std::mem::replace(&mut self.expected_kind, hint);
        let result = self.infer(expr);
        if let Some(kind) = self.expected_kind.take() {
            self.supply_enum(expr, &kind);
        }
        self.expected_kind = saved;
        result
    }

    /// Infer the conservative kind of an expression, reporting the
    /// member/index/operator rules along the way.
    fn infer(&mut self, expr: &Expr) -> Ty {
        let kind = self.infer_expr(expr);
        let (start, end) = expr.span();
        // Synthesized expressions carry no source position.
        if !self.dry_run && start.line != 0 {
            let key = (self.receiver().map(str::to_owned), start.byte, end.byte);
            let entry = self.typed.entry(key).or_insert_with(|| kind.clone());
            // A body walked again (a loop, a shared context) must agree.
            if *entry != kind {
                *entry = Ty::Unknown;
            }
        }
        kind
    }

    fn infer_expr(&mut self, expr: &Expr) -> Ty {
        match expr {
            Expr::IntLiteral { .. } => Ty::Int,
            Expr::BitLiteral { text, .. } => match crate::numeral::parse_based(text) {
                Ok(crate::numeral::Based::Mvl(vector)) => Ty::Mvl(vector.width()),
                _ => Ty::Int,
            },
            Expr::BitConcat { items, span } => self.infer_bit_concat(items, *span),
            Expr::RealLiteral { .. } => Ty::Real,
            Expr::BoolLiteral { .. } => Ty::Bool,
            Expr::StringLiteral { .. } => Ty::Str,
            Expr::Ident { name, span } => self.use_value(name, *span),
            Expr::Paren { expr, .. } => self.infer(expr),
            Expr::MemberAccess {
                object, name, span, ..
            } => {
                // A receiver gets no type from its member.
                self.check_untyped_enumerand(object);
                let object_ty = self.infer(object);
                self.infer_member(&object_ty, name, *span)
            }
            Expr::QualifiedField { base, field, .. } => {
                let object_ty = self.infer(base);
                self.infer_member(&object_ty, field, base.span())
            }
            Expr::Call { callee, args, span } => self.infer_call(callee, args, *span),
            Expr::Index { base, index, span } => {
                let base_ty = self.infer_with_hint(None, base);
                let index_ty = self.infer_with_hint(Some(Ty::Int), index);
                if matches!(base_ty, Ty::Mvl(_)) {
                    if has_opinion(&index_ty) && !matches!(index_ty, Ty::Int | Ty::Enum(_)) {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!(
                                "bit index has kind '{}' — an integer is required",
                                index_ty.name()
                            ),
                            index.span(),
                        ));
                    }
                    Ty::Mvl(1)
                } else if let Ty::List(element) = base_ty {
                    if has_opinion(&index_ty) && !matches!(index_ty, Ty::Int | Ty::Enum(_)) {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!(
                                "list index has kind '{}' — an integer is required",
                                index_ty.name()
                            ),
                            index.span(),
                        ));
                    }
                    *element
                } else if has_opinion(&base_ty) {
                    self.diagnostics.push(self.error(
                        "E0222",
                        format!(
                            "indexing a value of kind '{}' — only a list is indexable",
                            base_ty.name()
                        ),
                        *span,
                    ));
                    Ty::Unknown
                } else {
                    Ty::Unknown
                }
            }
            Expr::Binary {
                op:
                    crate::ast::BinaryOp::LogicalAnd
                    | crate::ast::BinaryOp::LogicalOr
                    | crate::ast::BinaryOp::Imply,
                ..
            } => self.infer_guard(expr).0,
            Expr::Binary { op, lhs, rhs, span } => self.infer_binary(*op, lhs, rhs, *span),
            Expr::Unary { op, expr, span } => self.infer_unary(*op, expr, *span),
            Expr::New { ty, inits, .. } => {
                if let Some(ty) = ty {
                    self.check_type_expr(ty);
                }
                let candidate = ty
                    .as_ref()
                    .map(|ty| self.type_of(ty))
                    .or_else(|| self.expected_kind.clone());
                let candidate = match candidate {
                    Some(Ty::List(element)) if ty.is_none() => Some(*element),
                    other => other,
                };
                let result = match candidate {
                    Some(kind @ (Ty::Object(_) | Ty::Sync | Ty::Iterator)) => kind,
                    _ => Ty::Unknown,
                };
                // The runtime's with block has a fresh frame and the new
                // object as me. Caller locals and return types do not apply.
                let old_me = self.me_type;
                let old_static = self.static_context.take();
                let old_expected = self.expected_kind.take();
                let old_return = self.return_ty.take();
                let old_frame = std::mem::take(&mut self.frame);
                let old_item = self.item_scope.take();
                let old_unknown = self.unknown_receiver;
                self.me_type = match &result {
                    Ty::Object(name) => self.find_type(name).map(|ty| ty.name.as_str()),
                    _ => None,
                };
                self.unknown_receiver = self.me_type.is_none();
                let old_outer = self.outer_receiver;
                self.outer_receiver = old_me.or(old_static).or(old_outer);
                self.check_body(inits);
                self.outer_receiver = old_outer;
                self.unknown_receiver = old_unknown;
                self.item_scope = old_item;
                self.frame = old_frame;
                self.return_ty = old_return;
                self.me_type = old_me;
                self.static_context = old_static;
                self.expected_kind = old_expected;
                result
            }
            Expr::ListConcat { items, .. } => {
                if let Some(Ty::List(element)) = self.expected_kind.clone()
                    && matches!(*element, Ty::List(_))
                {
                    for item in items {
                        let kind = self.infer_with_hint(Some(element.as_ref().clone()), item);
                        self.check_assignable(&kind, &element, item.span(), "nested list element");
                    }
                    return Ty::List(element);
                }
                let mut element = None;
                for item in items {
                    let kind = match self.infer(item) {
                        Ty::List(element) => *element, // Concatenation flattens list operands.
                        kind => kind,
                    };
                    element = Some(match element {
                        None => kind,
                        Some(previous) => shared_kind(previous, kind),
                    });
                }
                Ty::List(Box::new(element.unwrap_or(Ty::Unknown)))
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                let (_, facts) = self.infer_guard(cond);
                let (left, right) = self.either_path(
                    &facts,
                    |this| this.infer(then_expr),
                    |this| this.infer(else_expr),
                );
                shared_kind(left, right)
            }
            Expr::InSet { element, set, span } => {
                self.check_membership(element, set, *span);
                Ty::Bool
            }
            Expr::IsA {
                expr,
                ty,
                binding,
                negated,
                span,
            } => {
                self.infer(expr);
                self.check_type_expr(ty);
                if !*negated && let Some(name) = binding {
                    // Bound only when the test succeeds.
                    self.binding_writes.push(name.clone());
                    let id = self.uses.declared(name, *span);
                    let kind = self.type_of(ty);
                    self.kinds.insert(id, kind);
                    self.frame.may_define(name, id);
                }
                Ty::Bool
            }
            Expr::CastAs { expr, ty, .. } => {
                // `red.as_a(light_t)` names the type; `red.as_a(int)` does not.
                if !matches!(ty, TypeExpr::Named { name, .. } if self.names.is_enumeral_type(name))
                {
                    self.check_untyped_enumerand(expr);
                }
                self.infer(expr);
                self.check_type_expr(ty);
                // Several runtime casts preserve the input value. Do not
                // assume that the spelled target determines its value kind.
                Ty::Unknown
            }
            Expr::BitSlice {
                base, high, low, ..
            } => {
                let base_ty = self.infer(base);
                self.infer(high);
                self.infer(low);
                match (base_ty, constant_bound(high), constant_bound(low)) {
                    (Ty::Mvl(width), Some(high_bit), Some(low_bit)) => {
                        if low_bit > high_bit || high_bit >= width as i128 {
                            self.diagnostics.push(self.error(
                                "E0780",
                                format!(
                                    "bit slice [{high_bit}:{low_bit}] is outside the \
                                     {width}-bit MVL vector"
                                ),
                                expr.span(),
                            ));
                            Ty::Unknown
                        } else {
                            Ty::Mvl((high_bit - low_bit + 1) as usize)
                        }
                    }
                    _ => Ty::Int,
                }
            }
            Expr::InTable { tuple, rows, .. } => {
                let kinds: Vec<Ty> = tuple
                    .iter()
                    .map(|expr| {
                        // Rows are matched against this value, so it
                        // needs a type of its own.
                        self.check_untyped_enumerand(expr);
                        self.infer(expr)
                    })
                    .collect();
                for row in rows {
                    for (position, item) in row.iter().enumerate() {
                        let kind = kinds.get(position).unwrap_or(&Ty::Unknown);
                        match item {
                            crate::ast::TableElem::Scalar(expr) => {
                                self.infer(expr);
                                self.supply_enum(expr, kind);
                            }
                            crate::ast::TableElem::Set(set) => {
                                self.check_set(set);
                                if let crate::ast::InSetExpr::Items(items) = set {
                                    for value in items {
                                        self.supply_enum(value, kind);
                                    }
                                }
                            }
                            crate::ast::TableElem::TypeSet { ty, .. } => self.check_type_expr(ty),
                        }
                    }
                }
                Ty::Bool
            }
            Expr::SetLiteral { items, .. } => {
                // A set records no element type (5.2.12), so nothing
                // chooses among several declarations of an enumerand.
                self.check_untyped_set(items);
                self.check_set(items);
                Ty::Set
            }
            Expr::ChosenFrom { target, list, .. } => {
                self.infer(target);
                self.infer(list);
                Ty::Unknown // A generation directive, not an ordinary value.
            }
            Expr::Select { arms, .. } => {
                for arm in arms {
                    self.infer(&arm.weight);
                }
                // Choice tokens include a separate distribution grammar.
                Ty::Unknown
            }
            Expr::Evaluate {
                ty,
                var,
                body,
                span,
            } => {
                if let Some(ty) = ty {
                    self.check_type_expr(ty);
                }
                let result = ty
                    .as_ref()
                    .map(|ty| self.type_of(ty))
                    .or_else(|| self.expected_kind.clone())
                    .unwrap_or(Ty::Unknown);
                let saved = self.expected_kind.take();
                let var = var.as_deref().unwrap_or("value");
                let outer = self.frame.get(var).cloned();
                self.bind_local(var, *span, result.clone());
                self.check_body(body);
                self.frame.restore(var, outer);
                self.expected_kind = saved;
                result
            }
            Expr::StaticAccess {
                type_name,
                member,
                member_span,
                ..
            } => {
                let names = self.names;
                let binding = names
                    .composed_static_binding(type_name, member)
                    .or_else(|| names.composed_static_event_binding(type_name, member))
                    .or_else(|| names.composed_static_method_binding(type_name, member));
                let enumerand = self
                    .find_type(type_name)
                    .and_then(|ty| ty.enumerals.iter().find(|entry| entry.name == *member));
                let target = match (binding, enumerand) {
                    (Some(id), _) => UseTarget::Resolved(id),
                    (None, Some(entry)) => {
                        UseTarget::Resolved(self.uses.declared(member, entry.name_span))
                    }
                    (None, None) => UseTarget::Unresolved(uses::NO_MEMBER),
                };
                self.check_qualifier(type_name, *member_span);
                self.record(member, *member_span, target);
                self.static_field(type_name, member).unwrap_or(Ty::Unknown)
            }
            // Leaves without ordinary expression children.
            Expr::Formal { .. } | Expr::HdlPath { .. } | Expr::AnnotationTypeRef { .. } => {
                Ty::Unknown
            }
            Expr::SetOfValues { ty, .. } => {
                self.check_type_expr(ty);
                Ty::Set
            }
        }
    }

    /// Membership accepts a scalar or a contained list (4.11.6). Do not
    /// confuse list containment with comparing a list against one scalar.
    /// The set representation erases its scalar domain, so domain-specific
    /// enum/bool/numeric compatibility remains conservative.
    fn check_membership(
        &mut self,
        element: &Expr,
        set: &crate::ast::InSetExpr,
        span: crate::ast::Span,
    ) {
        let kind = self.infer_with_hint(None, element);
        let item = match &kind {
            Ty::List(item) => item.as_ref(),
            kind => kind,
        };
        // Neither side of `red in [red]` gives the other a type.
        if let crate::ast::InSetExpr::Items(items) = set
            && self.is_ambiguous_enumerand(element)
            && items.iter().all(|value| self.is_ambiguous_enumerand(value))
        {
            self.check_untyped_enumerand(element);
        }
        self.check_membership_set(element, item, set, span);
        self.check_set_enum_types(set);
    }

    /// A bracket set literal's named values (single values and range
    /// bounds, across every part of a mixed literal) are enumerals of
    /// one enumerated type: `[red, small .. large]` mixing `color_t`
    /// with `size_t` is rejected (4.11.6, 5.2.12). Names and member
    /// paths (`x.c`, `x.l[0]`, `x.f()`) take their declared kind; an
    /// enumerand declared by several types names none, and other
    /// expressions (whose kind may come from such an enumerand) are
    /// skipped.
    fn check_set_enum_types(&mut self, set: &crate::ast::InSetExpr) {
        if matches!(set, crate::ast::InSetExpr::Expr(_)) {
            return;
        }
        let mut first: Option<String> = None;
        for expr in set.sub_exprs() {
            let mut inner = expr;
            while let Expr::Paren { expr, .. } = inner {
                inner = expr;
            }
            let kind = match inner {
                Expr::Ident { name, span } => {
                    if self.names.is_enumerand_ambiguous(name) {
                        continue;
                    }
                    self.use_value(name, *span)
                }
                Expr::MemberAccess { .. }
                | Expr::QualifiedField { .. }
                | Expr::Index { .. }
                | Expr::Call { .. } => {
                    // The set's parts were already checked; re-inference
                    // is static, so drop its repeated diagnostics.
                    let before = self.diagnostics.len();
                    let writes = self.binding_writes.len();
                    let kind = self.infer_with_hint(None, inner);
                    self.diagnostics.truncate(before);
                    self.binding_writes.truncate(writes);
                    kind
                }
                _ => continue,
            };
            let Ty::Enum(type_name) = kind else {
                continue;
            };
            match &first {
                None => first = Some(type_name),
                Some(expected) if *expected != type_name => {
                    let message = format!(
                        "the set literal mixes enumerals of '{expected}' and '{type_name}'"
                    );
                    self.diagnostics
                        .push(self.error("E0223", message, expr.span()));
                    return;
                }
                Some(_) => {}
            }
        }
    }

    /// [`Self::check_membership`] over one set shape, with `item` the
    /// element's scalar kind (a contained list's item kind).
    fn check_membership_set(
        &mut self,
        element: &Expr,
        item: &Ty,
        set: &crate::ast::InSetExpr,
        span: crate::ast::Span,
    ) {
        match set {
            crate::ast::InSetExpr::Items(items) => {
                for value in items {
                    let other = self.infer_with_hint(None, value);
                    self.supply_enum(value, item);
                    self.supply_enum(element, &other);
                    self.check_comparison(item, &other, value.span());
                }
            }
            crate::ast::InSetExpr::Range(low, high) => {
                let low_kind = self.infer_with_hint(None, low);
                let high_kind = self.infer_with_hint(None, high);
                for (bound, kind) in [(low, &low_kind), (high, &high_kind)] {
                    self.supply_enum(bound, item);
                    self.supply_enum(element, kind);
                }
                for (kind, location) in [
                    (item, element.span()),
                    (&low_kind, low.span()),
                    (&high_kind, high.span()),
                ] {
                    self.check_set_scalar(kind, location);
                }
            }
            // A mixed literal (`[3, 7 .. 9]`): each part as written.
            crate::ast::InSetExpr::Union(parts) => {
                for part in parts {
                    self.check_membership_set(element, item, part, span);
                }
            }
            crate::ast::InSetExpr::Expr(container) => {
                let container_kind = self.infer_with_hint(None, container);
                if let Ty::List(other) = &container_kind {
                    self.supply_enum(element, other);
                }
                self.supply_enum(container, &Ty::List(Box::new(item.clone())));
                match container_kind {
                    Ty::List(other) => self.check_comparison(item, &other, span),
                    Ty::Set => self.check_set_scalar(item, element.span()),
                    Ty::Unknown => {}
                    kind => self.diagnostics.push(self.error(
                        "E0223",
                        format!("membership requires a list or set, got '{}'", kind.name()),
                        container.span(),
                    )),
                }
            }
        }
    }

    fn check_set_scalar(&mut self, kind: &Ty, span: crate::ast::Span) {
        // Real/numeric conversion and enumeral domains need finer types;
        // reject only definitely non-scalar families here (5.2.12).
        if has_opinion(kind) && !matches!(kind, Ty::Int | Ty::Real | Ty::Enum(_) | Ty::Bool) {
            self.diagnostics.push(self.error(
                "E0223",
                format!("set membership operand has kind '{}' — a numeric, boolean or enumeral value is required", kind.name()),
                span,
            ));
        }
    }

    fn check_set(&mut self, set: &crate::ast::InSetExpr) {
        for expr in set.sub_exprs() {
            self.infer(expr);
        }
        self.check_set_enum_types(set);
    }

    /// Traverse temporal value children without inventing an event type or
    /// imposing a new temporal operand rule (clauses 11-13).
    fn check_temporal(&mut self, te: &crate::ast::TemporalExpr) {
        use crate::ast::TemporalExpr;
        match te {
            TemporalExpr::True { expr } | TemporalExpr::EdgeSample { expr, .. } => {
                self.infer(expr);
            }
            TemporalExpr::Exec { te, body } => {
                self.check_temporal(te);
                // Run when the expression succeeds, in the same frame.
                self.optional_path(&Proofs::new(), |this| this.check_body(body));
            }
            TemporalExpr::Repeat { low, high, te, .. } => {
                if let Some(low) = low {
                    self.infer(low);
                }
                // ~[n] stores one written expression as both bounds.
                if high != low
                    && let Some(high) = high
                {
                    self.infer(high);
                }
                self.check_temporal(te);
            }
            TemporalExpr::Sequence { items } => {
                for item in items {
                    self.check_temporal(item);
                }
            }
            TemporalExpr::Yield { lhs, rhs }
            | TemporalExpr::And(lhs, rhs)
            | TemporalExpr::Or(lhs, rhs)
            | TemporalExpr::Sampled {
                te: lhs,
                event: rhs,
            } => {
                self.check_temporal(lhs);
                self.check_temporal(rhs);
            }
            TemporalExpr::Not(te)
            | TemporalExpr::Fail(te)
            | TemporalExpr::Eventually(te)
            | TemporalExpr::Detach(te)
            | TemporalExpr::Group(te) => self.check_temporal(te),
            TemporalExpr::IndexedEventRef { target } => {
                if let Expr::MemberAccess { object, .. } = target {
                    self.infer(object);
                }
            }
            TemporalExpr::EventRef { path } => {
                if let Some(span) = self.event_span {
                    self.check_event_path(path, span);
                }
            }
            TemporalExpr::Cycle => {}
        }
    }

    fn check_coverage_boolean(&mut self, expr: Option<&Expr>, option: &str) {
        if let Some(expr) = expr {
            let value = self.infer(expr);
            self.check_assignable(
                &value,
                &Ty::Bool,
                expr.span(),
                &format!("coverage {option}"),
            );
        }
    }

    /// An event named where the source writes an expression (`emit`, a
    /// sampling event): bound in the event namespace.
    fn use_event(&mut self, expr: &Expr) {
        match expr {
            Expr::Paren { expr, .. } => self.use_event(expr),
            Expr::Ident { name, span } => {
                let target = self.event_target(name);
                self.record(name, *span, target);
            }
            Expr::MemberAccess { object, .. } => {
                self.infer(object);
            }
            Expr::StaticAccess { .. } => {
                self.infer(expr);
            }
            _ => {}
        }
    }

    /// The binding of a bare event name: an event, event port, `event`
    /// field or cover group (`emit` samples it) of the receiver, else a
    /// local or parameter holding the event.
    fn event_target(&mut self, name: &str) -> UseTarget {
        // `sim` is the simulator's callback pseudo-event.
        if crate::interp::is_every_cycle_event(name) || matches!(name, "cycle" | "sim") {
            return self.predefined(name);
        }
        let member = name.strip_suffix('$').unwrap_or(name);
        if let Some(owner) = self.receiver() {
            let names = self.names;
            let binding = names
                .composed_member_binding(owner, Namespace::Event, member)
                .or_else(|| names.composed_port_binding(owner, member))
                .or_else(|| names.composed_member_binding(owner, Namespace::Value, member));
            if let Some(id) = binding {
                return UseTarget::Resolved(id);
            }
            let group = self
                .find_type(owner)
                .and_then(|ty| ty.covers.iter().find(|group| group.name == member));
            if let Some(group) = group {
                return UseTarget::Resolved(self.uses.declared(member, group.name_span));
            }
        }
        self.lookup(name).0
    }

    fn static_field(&self, owner: &str, name: &str) -> Option<Ty> {
        let namespace = crate::resolve::Namespace::Value;
        let position = self.names.composed_static_index(owner, namespace, name)?;
        let field = self.elaborated.static_fields.get(owner)?.get(position)?;
        Some(self.type_of(&field.ty))
    }

    /// Prefer the declaration over an extension that precedes it in the file.
    fn static_method(&self, owner: &str, name: &str) -> Option<&'a MethodDecl> {
        let namespace = crate::resolve::Namespace::Method;
        let first = self.names.composed_static_index(owner, namespace, name)?;
        let methods = self.elaborated.static_methods.get(owner)?;
        let position = self
            .names
            .static_prototype_index(owner, name)
            .unwrap_or(first);
        methods.get(position)
    }

    /// A field or method name on a known receiver kind: the field's
    /// declared kind, or a known method's return kind (a method name
    /// read as a value falls to Unknown — it is rarely intended).
    fn infer_member(&mut self, object_ty: &Ty, name: &str, span: crate::ast::Span) -> Ty {
        let target = self.member_target(object_ty, name);
        self.check_static_through_instance(object_ty, name, span);
        self.record(name, span, target);
        let Ty::Object(type_name) = object_ty else {
            return Ty::Unknown;
        };
        // The `path$` tick access (clause 23) and any other sigil
        // spelling is not a member lookup.
        if name.contains('$') {
            return Ty::Unknown;
        }
        let Some(t) = self.find_type(type_name) else {
            return Ty::Unknown;
        };
        if let Some(field) = self.field_of(t, name) {
            return self.type_of(&field.ty);
        }
        if let Some(method) = self.methods_from(t, name).first() {
            return method
                .return_type
                .as_ref()
                .map(|rt| self.type_of(rt))
                .unwrap_or(Ty::Void);
        }
        if self.declares_event_or_port(t, name) {
            return Ty::Unknown;
        }
        // A subtype of this receiver may declare the member in a `when`
        // view. The runtime revalidates the live determinants before the
        // access, so it has the kind the declarations share, and no
        // E0221 applies.
        if self.subtype_declares_member(type_name, name) {
            return self.subtype_member_kind(type_name, name);
        }
        // When-only members exist conditionally; a type with `when`
        // views stays silent on unknown members.
        if !t.whens.is_empty() {
            return Ty::Unknown;
        }
        // The predefined any-instance members are not declared per type.
        if PREDEFINED_MEMBERS.contains(&name) {
            return Ty::Unknown;
        }
        self.diagnostics.push(self.error(
            "E0221",
            format!("'{type_name}' has no field or method '{name}'"),
            span,
        ));
        Ty::Unknown
    }

    /// The binding a member name has on a receiver of this kind.
    fn member_target(&mut self, object_ty: &Ty, name: &str) -> UseTarget {
        let type_name = match object_ty {
            Ty::Object(type_name) => type_name,
            Ty::Unknown | Ty::Void => return UseTarget::Unresolved(uses::UNKNOWN_RECEIVER),
            _ => return self.predefined(name),
        };
        if name.contains('$') {
            return UseTarget::Unresolved(uses::HDL_ACCESS);
        }
        let names = self.names;
        let binding = names
            .composed_member_binding(type_name, Namespace::Value, name)
            .or_else(|| names.composed_member_binding(type_name, Namespace::Method, name))
            .or_else(|| names.composed_member_binding(type_name, Namespace::Event, name))
            .or_else(|| names.composed_port_binding(type_name, name));
        match binding {
            Some(id) => UseTarget::Resolved(id),
            None if self.subtype_declares_member(type_name, name) => {
                UseTarget::Unresolved(uses::SUBTYPE_ONLY)
            }
            None if PREDEFINED_MEMBERS.contains(&name) => self.predefined(name),
            None => UseTarget::Unresolved(uses::NO_MEMBER),
        }
    }

    /// Whether the composed type declares an event or port `name`.
    fn declares_event_or_port(&self, ty: &ElaboratedType, name: &str) -> bool {
        let namespace = crate::resolve::Namespace::Event;
        self.names
            .composed_member_index(&ty.name, namespace, name)
            .is_some()
            || self.names.composed_port_index(&ty.name, name).is_some()
    }

    /// The kind of a member declared only below `type_name`: what every
    /// subtype that has it agrees on.
    fn subtype_member_kind(&self, type_name: &str, name: &str) -> Ty {
        let mut kinds = self.subtypes_of(type_name).filter_map(|ty| {
            if let Some(field) = self.field_of(ty, name) {
                return Some(self.type_of(&field.ty));
            }
            let method = self.methods_from(ty, name).first()?;
            Some(
                method
                    .return_type
                    .as_ref()
                    .map_or(Ty::Void, |ty| self.type_of(ty)),
            )
        });
        let first = kinds.next().unwrap_or(Ty::Unknown);
        kinds.fold(first, shared_kind)
    }

    fn subtype_declares_instance_member(&self, type_name: &str, name: &str) -> bool {
        self.subtypes_of(type_name).any(|ty| {
            self.field_of(ty, name)
                .is_some_and(|field| !field.is_static)
                || self
                    .methods_from(ty, name)
                    .iter()
                    .any(|method| !method.is_static)
        })
    }

    fn subtypes_of<'s>(
        &'s self,
        type_name: &'s str,
    ) -> impl Iterator<Item = &'a ElaboratedType> + 's {
        self.types.iter().filter(move |ty| {
            let mut base = ty.base.as_deref();
            for _ in 0..self.types.len() {
                match base {
                    Some(current) if current == type_name => return ty.name != type_name,
                    Some(current) => {
                        base = self
                            .find_type(current)
                            .and_then(|candidate| candidate.base.as_deref());
                    }
                    None => break,
                }
            }
            false
        })
    }

    fn subtype_declares_member(&self, type_name: &str, name: &str) -> bool {
        self.types.iter().any(|ty| {
            if ty.name == type_name {
                return false;
            }
            let mut base = ty.base.as_deref();
            let mut descendant = false;
            while let Some(current) = base {
                if current == type_name {
                    descendant = true;
                    break;
                }
                base = self
                    .find_type(current)
                    .and_then(|candidate| candidate.base.as_deref());
            }
            descendant
                && (self.field_of(ty, name).is_some()
                    || !self.methods_from(ty, name).is_empty()
                    || self.declares_event_or_port(ty, name))
        })
    }

    fn infer_call(&mut self, callee: &Expr, args: &[Expr], span: crate::ast::Span) -> Ty {
        let saved = self.expected_kind.take();
        let result = self.infer_call_inner(callee, args, span);
        self.expected_kind = saved;
        if let Expr::MemberAccess { object, name, .. } = callee {
            self.supply_list_argument(object, name, args);
        }
        if let Expr::MemberAccess { object, name, .. } = callee
            && matches!(name.as_str(), "add" | "add0" | "push" | "push0" | "insert")
            && let Some(item) = args.last()
            && let Some(receiver) = self.declared_type(object)
            && let TypeExpr::List { element, .. } = self.unaliased(&receiver)
        {
            let element = (**element).clone();
            self.check_store_width(item, &element);
        }
        result
    }

    /// Predefined list methods whose argument takes its type from the
    /// receiver (27.3, 27.8): an element, a whole list or a key.
    fn supply_list_argument(&mut self, object: &Expr, name: &str, args: &[Expr]) {
        let keyed = matches!(name, "key" | "key_exists" | "key_index");
        let whole = name == "is_a_permutation";
        if !(keyed || whole || matches!(name, "add" | "add0" | "push" | "push0" | "insert")) {
            return;
        }
        let item = if keyed { args.first() } else { args.last() };
        let Some(item) = item else {
            return;
        };
        let Some(receiver) = self.declared_type(object) else {
            return;
        };
        let TypeExpr::List { element, key, .. } = self.unaliased(&receiver).clone() else {
            return;
        };
        let element_kind = self.type_of(&element);
        let kind = if whole {
            Ty::List(Box::new(element_kind))
        } else if keyed {
            match key.and_then(|key| self.key_kind(&element_kind, &key)) {
                Some(kind) => kind,
                None => return,
            }
        } else if matches!(item, Expr::ListConcat { .. }) && !matches!(element_kind, Ty::List(_)) {
            Ty::List(Box::new(element_kind))
        } else {
            element_kind
        };
        self.supply_enum(item, &kind);
    }

    /// The kind of a keyed list's key expression over one element.
    fn key_kind(&self, element: &Ty, key: &Expr) -> Option<Ty> {
        let (owner, name) = match key {
            Expr::Ident { name, .. } if name == "it" => return Some(element.clone()),
            Expr::Ident { name, .. } => (element.clone(), name),
            Expr::MemberAccess { object, name, .. } => (self.key_kind(element, object)?, name),
            _ => return None,
        };
        let Ty::Object(owner) = owner else {
            return None;
        };
        let field = self.field_of(self.find_type(&owner)?, name)?;
        Some(self.type_of(&field.ty))
    }

    fn infer_arguments(&mut self, args: &[Expr], method: Option<&MethodDecl>) -> Vec<Ty> {
        args.iter()
            .enumerate()
            .map(|(index, arg)| {
                let hint = method
                    .and_then(|method| method.params.get(index))
                    .and_then(|parameter| parameter.ty.as_ref())
                    .map(|ty| self.type_of(ty));
                self.infer_with_hint(hint, arg)
            })
            .collect()
    }

    /// Clause 27 routines that use an index consume an integer value
    /// directly, without the numeric conversions allowed by assignment.
    fn check_list_routine_index(&mut self, kind: &Ty, span: crate::ast::Span, routine: &str) {
        if !matches!(kind, Ty::Unknown | Ty::Int) {
            self.diagnostics.push(self.error(
                "E0223",
                format!(
                    "{routine}() requires an integer index, got '{}'",
                    kind.name()
                ),
                span,
            ));
        }
    }

    fn check_list_mutation_item(&mut self, item: &Ty, element: &Ty, span: crate::ast::Span) {
        if let Ty::List(inner) = item
            && compatible(inner, element, self.types, self.names)
        {
            return;
        }
        self.check_assignable(item, element, span, "list mutation item");
    }

    fn infer_list_value_call(
        &mut self,
        name: &str,
        args: &[Expr],
        kinds: &[Ty],
        element: &Ty,
    ) -> Ty {
        match (name, args, kinds) {
            ("key", _, _) | ("top" | "top0" | "pop" | "pop0", [], []) => element.clone(),
            ("copy" | "reverse", [], []) => Ty::List(Box::new(element.clone())),
            ("exists" | "delete" | "fast_delete", [index], [kind]) => {
                self.check_list_routine_index(kind, index.span(), name);
                if name == "exists" { Ty::Bool } else { Ty::Void }
            }
            ("add" | "add0" | "push" | "push0", [item], [kind]) => {
                self.check_list_mutation_item(kind, element, item.span());
                Ty::Void
            }
            ("insert", [index, item], [index_kind, item_kind]) => {
                self.check_list_routine_index(index_kind, index.span(), name);
                self.check_list_mutation_item(item_kind, element, item.span());
                Ty::Void
            }
            ("is_a_permutation", [other], [kind]) => {
                // Dissimilar element kinds can be compared and return false.
                let list = Ty::List(Box::new(Ty::Unknown));
                self.check_assignable(kind, &list, other.span(), "permutation argument");
                Ty::Bool
            }
            ("clear", [], []) => Ty::Void,
            ("flatten", _, _) => {
                let mut leaf = element;
                while let Ty::List(inner) = leaf {
                    leaf = inner;
                }
                Ty::List(Box::new(leaf.clone()))
            }
            ("size" | "max_index" | "key_index", _, _) => Ty::Int,
            ("is_empty" | "has" | "all_equal" | "key_exists", _, _) => Ty::Bool,
            _ => Ty::Unknown,
        }
    }

    fn infer_call_inner(&mut self, callee: &Expr, args: &[Expr], span: crate::ast::Span) -> Ty {
        // Builtin routines: `out`, `append`, `pack`, ... — the runtime
        // dispatches by name; the checker stays out of their argument
        // shapes (E0402 at run time is the authority there).
        if let Expr::Ident { name, .. } = callee
            && crate::builtins::is_builtin_routine(name)
        {
            let target = self.predefined(name);
            self.record(name, callee.span(), target);
            let words = if name.starts_with("set_config") {
                self.bind_option_words(args)
            } else {
                Vec::new()
            };
            for (position, arg) in args.iter().enumerate() {
                if !words.contains(&position) {
                    self.infer(arg);
                }
            }
            return match name.as_str() {
                "append" => Ty::Str,
                "out" | "outf" | "dut_error" | "error" | "message" | "messagef" | "stop_run"
                | "raise_objection" | "drop_objection" | "set_check" | "set_check_by_name"
                | "do_bind" | "set_config" | "set_config_max" | "hdl_load" | "hdl_set"
                | "hdl_run" | "hdl_sync" | "hdl_finish" => Ty::Void,
                "rgf_get_range" => Ty::Set,
                "rgf_was_generated" | "rgf_was_reduced" => Ty::Bool,
                "pack" | "swap" | "hdl_get" => Ty::Int,
                _ => Ty::Unknown,
            };
        }
        match callee {
            // A bare method call on `me`.
            Expr::Ident {
                name,
                span: callee_span,
            } => {
                let target = self.callee_target(name);
                if target == UseTarget::Unresolved(uses::UNKNOWN_NAME) {
                    self.report_unresolved("method", name, *callee_span);
                }
                self.record(name, *callee_span, target);
                let me_name = self.me_type.map(str::to_owned);
                let method = me_name
                    .as_deref()
                    .and_then(|type_name| self.find_type(type_name))
                    .and_then(|t| self.declared_method(t, name));
                let port_signature = if method.is_none() {
                    me_name
                        .as_deref()
                        .and_then(|type_name| self.out_method_port_signature(type_name, name))
                } else {
                    None
                };
                if let Some((signature, port, type_name)) = port_signature {
                    let argument_types = self.infer_arguments(args, Some(signature));
                    self.check_args(signature, args, &argument_types);
                    self.check_method_port_arity(signature, port, type_name, args, span);
                    return signature
                        .return_type
                        .as_ref()
                        .map(|rt| self.type_of(rt))
                        .unwrap_or(Ty::Void);
                }
                let method = method.or_else(|| {
                    let owner = crate::elab::inherited_static_method_owner(
                        &self.elaborated.types,
                        self.names,
                        self.static_context?,
                        name,
                    )?;
                    self.static_method(owner, name)
                });
                let Some(method) = method else {
                    for arg in args {
                        self.infer(arg);
                    }
                    return Ty::Unknown;
                };
                let return_ty = method
                    .return_type
                    .as_ref()
                    .map(|rt| self.type_of(rt))
                    .unwrap_or(Ty::Void);
                let argument_types = self.infer_arguments(args, Some(method));
                self.check_args(method, args, &argument_types);
                return_ty
            }
            Expr::MemberAccess {
                object,
                name,
                span: member_span,
                ..
            } => {
                let object_ty = self.infer(object);
                if object_ty == Ty::Unknown {
                    self.open_calls.insert(name.clone());
                }
                let target = self.member_target(&object_ty, name);
                self.check_static_through_instance(&object_ty, name, *member_span);
                self.record(name, *member_span, target);
                if name == "resize"
                    && let Ty::List(element) = &object_ty
                {
                    for (index, arg) in args.iter().enumerate() {
                        let (expected, purpose) = match index {
                            0 => (Ty::Int, "resize size"),
                            1 if matches!(arg, Expr::Ident { name, .. } if name == "UNDEF") => {
                                self.infer(arg);
                                continue;
                            }
                            1 => (element.as_ref().clone(), "resize filler"),
                            2 => (Ty::Bool, "resize keep_old"),
                            _ => break,
                        };
                        let actual = self.infer_with_hint(Some(expected.clone()), arg);
                        self.check_assignable(&actual, &expected, arg.span(), purpose);
                    }
                    return Ty::Void;
                }
                if name == "get_indices" && matches!(object_ty, Ty::List(_)) {
                    let index_list = Ty::List(Box::new(Ty::Int));
                    for arg in args {
                        let actual = self.infer_with_hint(Some(index_list.clone()), arg);
                        if let Ty::List(element) = &actual
                            && matches!(element.as_ref(), Ty::Real | Ty::Enum(_))
                        {
                            self.check_list_routine_index(element, arg.span(), name);
                        } else {
                            self.check_assignable(
                                &actual,
                                &index_list,
                                arg.span(),
                                "get_indices argument",
                            );
                        }
                    }
                    return object_ty;
                }
                if name == "sort_by_field"
                    && let Ty::List(element) = &object_ty
                {
                    if let [arg] = args {
                        if let Some(field) = crate::builtins::sort_field_name(arg) {
                            // The argument names a field of the element.
                            self.infer_member(element, field, arg.span());
                        } else {
                            self.infer(arg);
                            self.diagnostics.push(self.error(
                                "E0223",
                                "sort_by_field() requires a field name".to_owned(),
                                arg.span(),
                            ));
                        }
                    } else {
                        for arg in args {
                            self.infer(arg);
                        }
                        self.diagnostics.push(self.error(
                            "E0223",
                            "sort_by_field() requires one field name".to_owned(),
                            span,
                        ));
                    }
                    return object_ty;
                }
                if matches!(name.as_str(), "apply" | "split")
                    && let Ty::List(element) = &object_ty
                {
                    let mut mapped = Ty::Unknown;
                    self.with_items(span, element.as_ref().clone(), |this| {
                        for arg in args {
                            mapped = this.infer(arg);
                            if name == "apply" && matches!(mapped, Ty::Void | Ty::List(_)) {
                                this.diagnostics.push(this.error(
                                    "E0223",
                                    "apply() requires a single value per item".to_owned(),
                                    arg.span(),
                                ));
                            }
                        }
                    });
                    return Ty::List(Box::new(if name == "apply" { mapped } else { Ty::Unknown }));
                }
                if matches!(name.as_str(), "crc_8" | "crc_32" | "crc_32_flip")
                    && let Ty::List(_) = &object_ty
                {
                    for argument in args {
                        let kind = self.infer(argument);
                        self.check_list_routine_index(&kind, argument.span(), name);
                    }
                    if args.len() != 2 {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!("{name}() expects a byte offset and count"),
                            span,
                        ));
                    }
                    return Ty::Int;
                }
                if matches!(
                    name.as_str(),
                    "sum" | "product" | "average" | "min_value" | "max_value"
                ) && let Ty::List(element) = &object_ty
                    && args.len() <= 1
                {
                    let item_kind = if let [argument] = args {
                        self.with_items(span, element.as_ref().clone(), |this| this.infer(argument))
                    } else {
                        element.as_ref().clone()
                    };
                    // Numeric aliases and custom types are resolved by
                    // the normal kind checker before this point.
                    return match item_kind {
                        Ty::Int => Ty::Int,
                        Ty::Real => Ty::Real,
                        _ => Ty::Unknown,
                    };
                }
                let predicate = crate::builtins::is_list_predicate(name);
                if let Ty::List(element) = &object_ty
                    && (predicate
                        || matches!(
                            name.as_str(),
                            "min"
                                | "max"
                                | "min_index"
                                | "max_index"
                                | "all_different"
                                | "unique"
                                | "sort"
                        ))
                {
                    self.with_items(span, element.as_ref().clone(), |this| {
                        for arg in args {
                            let argument_ty =
                                this.infer_with_hint(predicate.then_some(Ty::Bool), arg);
                            if predicate {
                                this.check_assignable(
                                    &argument_ty,
                                    &Ty::Bool,
                                    arg.span(),
                                    "list predicate",
                                );
                            }
                        }
                    });
                    return match name.as_str() {
                        "min_index" | "max_index" | "first_index" | "last_index" | "count" => {
                            Ty::Int
                        }
                        "has" | "and_all" | "or_all" | "all_different" => Ty::Bool,
                        "all_indices" => Ty::List(Box::new(Ty::Int)),
                        "all" | "unique" | "sort" => object_ty,
                        _ => element.as_ref().clone(),
                    };
                }
                let method = self
                    .find_type(type_name_of(&object_ty))
                    .and_then(|ty| self.declared_method(ty, name));
                let port_signature = if method.is_none() && matches!(object_ty, Ty::Object(_)) {
                    self.out_method_port_signature(type_name_of(&object_ty), name)
                } else {
                    None
                };
                if let Some((signature, port, type_name)) = port_signature {
                    let argument_types = self.infer_arguments(args, Some(signature));
                    self.check_args(signature, args, &argument_types);
                    self.check_method_port_arity(signature, port, type_name, args, span);
                    return signature
                        .return_type
                        .as_ref()
                        .map(|rt| self.type_of(rt))
                        .unwrap_or(Ty::Void);
                }
                // The items of a list whose kind is unknown are still bound.
                let argument_types =
                    if object_ty == Ty::Unknown && method.is_none() && is_item_routine(name) {
                        self.with_items(span, Ty::Unknown, |this| this.infer_arguments(args, None))
                    } else {
                        self.infer_arguments(args, method)
                    };
                match &object_ty {
                    Ty::Object(_) => {
                        if let Some(method) = method {
                            self.check_args(method, args, &argument_types);
                            method
                                .return_type
                                .as_ref()
                                .map(|ty| self.type_of(ty))
                                .unwrap_or(Ty::Void)
                        } else {
                            // Already bound above; only the rule applies.
                            self.infer_member(&object_ty, name, *member_span)
                        }
                    }
                    Ty::List(element) => {
                        self.infer_list_value_call(name, args, &argument_types, element)
                    }
                    Ty::Sync => match name.as_str() {
                        "get_value" | "get_max_value" => Ty::Int,
                        "try_up" | "try_down" => Ty::Bool,
                        _ => Ty::Void,
                    },
                    Ty::Str | Ty::Int | Ty::Real | Ty::Bool | Ty::Enum(_) => match name.as_str() {
                        "to_string" => Ty::Str,
                        _ => Ty::Unknown,
                    },
                    _ => Ty::Unknown,
                }
            }
            // A subtype-qualified call (`p.red'f()`) — the field
            // resolution is the plain one (4.17.3).
            Expr::QualifiedField { base, field, .. } => {
                let object_ty = self.infer(base);
                if object_ty == Ty::Unknown {
                    self.open_calls.insert(field.clone());
                }
                let method = self
                    .find_type(type_name_of(&object_ty))
                    .and_then(|ty| self.declared_method(ty, field));
                let argument_types = self.infer_arguments(args, method);
                if let Some(method) = method {
                    self.check_args(method, args, &argument_types);
                    return method
                        .return_type
                        .as_ref()
                        .map(|ty| self.type_of(ty))
                        .unwrap_or(Ty::Void);
                }
                Ty::Unknown
            }
            Expr::StaticAccess {
                type_name,
                member,
                member_span,
                ..
            } => {
                let target = match self.names.composed_static_method_binding(type_name, member) {
                    Some(id) => UseTarget::Resolved(id),
                    None => UseTarget::Unresolved(uses::NO_MEMBER),
                };
                self.check_qualifier(type_name, *member_span);
                self.record(member, *member_span, target);
                let method = self.static_method(type_name, member);
                let argument_types = self.infer_arguments(args, method);
                let Some(method) = method else {
                    return Ty::Unknown; // E0307 ownership checks belong to elaboration.
                };
                self.check_args(method, args, &argument_types);
                method
                    .return_type
                    .as_ref()
                    .map(|ty| self.type_of(ty))
                    .unwrap_or(Ty::Void)
            }
            // Unknown callee kinds still have expression children.
            _ => {
                self.infer(callee);
                for arg in args {
                    self.infer(arg);
                }
                Ty::Unknown
            }
        }
    }

    /// The binding of a bare callee name: a method of `me`, an out method
    /// port or an inherited static method.
    fn callee_target(&mut self, name: &str) -> UseTarget {
        let names = self.names;
        let method = self.me_type.and_then(|owner| {
            names
                .composed_member_binding(owner, Namespace::Method, name)
                .or_else(|| names.composed_port_binding(owner, name.strip_suffix('$')?))
        });
        let inherited = || {
            let owner = crate::elab::inherited_static_method_owner(
                &self.elaborated.types,
                names,
                self.static_context?,
                name,
            )?;
            names.composed_static_method_binding(owner, name)
        };
        if let Some(id) = method.or_else(inherited) {
            UseTarget::Resolved(id)
        } else if PREDEFINED_MEMBERS.contains(&name) {
            self.predefined(name)
        } else if self
            .me_type
            .is_some_and(|owner| self.subtype_declares_member(owner, name))
        {
            UseTarget::Unresolved(uses::SUBTYPE_ONLY)
        } else if self.unknown_receiver {
            UseTarget::Unresolved(uses::UNKNOWN_RECEIVER)
        } else {
            UseTarget::Unresolved(uses::UNKNOWN_NAME)
        }
    }

    /// Check call arguments against the composed signature's typed
    /// parameters.
    fn check_args(&mut self, method: &MethodDecl, args: &[Expr], kinds: &[Ty]) {
        for (position, kind) in kinds.iter().enumerate() {
            if !self.dry_run {
                let entry = self
                    .calls
                    .entry((method.name.clone(), position))
                    .or_insert_with(|| kind.clone());
                *entry = shared_kind(entry.clone(), kind.clone());
            }
        }
        for (position, arg) in args.iter().enumerate() {
            let Some(param) = method.params.get(position) else {
                break;
            };
            let Some(param_ty) = &param.ty else {
                continue;
            };
            let target = self.type_of(param_ty);
            self.check_assignable(&kinds[position], &target, arg.span(), "argument");
            self.check_store_width(arg, param_ty);
        }
    }

    fn infer_binary(
        &mut self,
        op: crate::ast::BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: crate::ast::Span,
    ) -> Ty {
        use crate::ast::BinaryOp;
        let mut lhs_ty = self.infer(lhs);
        let mut rhs_ty = self.infer(rhs);
        // A sized literal beside a vector in a bitwise operator is read at
        // its declared width (see the runtime rule).
        if matches!(op, BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor) {
            if matches!(lhs_ty, Ty::Mvl(_)) && rhs_ty == Ty::Int {
                rhs_ty = literal_vector_ty(rhs).unwrap_or(rhs_ty);
            } else if matches!(rhs_ty, Ty::Mvl(_)) && lhs_ty == Ty::Int {
                lhs_ty = literal_vector_ty(lhs).unwrap_or(lhs_ty);
            }
        }
        // Neither side of `red == red` gives the other a type.
        if self.is_ambiguous_enumerand(lhs) && self.is_ambiguous_enumerand(rhs) {
            self.check_untyped_enumerand(lhs);
        }
        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod => {
                for (side, operand_ty) in [("left", &lhs_ty), ("right", &rhs_ty)] {
                    if has_opinion(operand_ty) && !numeric(operand_ty) {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!(
                                "the {side} operand of the arithmetic operator is '{}' — a number is required",
                                operand_ty.name()
                            ),
                            span,
                        ));
                    }
                }
                if lhs_ty == Ty::Unknown || rhs_ty == Ty::Unknown {
                    Ty::Unknown
                } else if matches!(lhs_ty, Ty::Real) || matches!(rhs_ty, Ty::Real) {
                    Ty::Real
                } else {
                    Ty::Int
                }
            }
            BinaryOp::Eq
            | BinaryOp::NotEq
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => {
                self.supply_enum(lhs, &rhs_ty);
                self.supply_enum(rhs, &lhs_ty);
                self.check_comparison(&lhs_ty, &rhs_ty, span);
                Ty::Bool
            }
            BinaryOp::LogicalAnd | BinaryOp::LogicalOr => {
                for operand_ty in [&lhs_ty, &rhs_ty] {
                    if has_opinion(operand_ty)
                        && !matches!(operand_ty, Ty::Bool | Ty::Int | Ty::Enum(_))
                    {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!(
                                "the logical operator's operand is '{}' — a boolean is required",
                                operand_ty.name()
                            ),
                            span,
                        ));
                    }
                }
                Ty::Bool
            }
            BinaryOp::BitAnd
            | BinaryOp::BitOr
            | BinaryOp::BitXor
            | BinaryOp::ShiftLeft
            | BinaryOp::ShiftRight => {
                for operand_ty in [&lhs_ty, &rhs_ty] {
                    if has_opinion(operand_ty) && !numeric(operand_ty) {
                        self.diagnostics.push(self.error(
                            "E0223",
                            format!(
                                "the bitwise operator's operand is '{}' — a number is required",
                                operand_ty.name()
                            ),
                            span,
                        ));
                    }
                }
                if let (Ty::Mvl(left), Ty::Mvl(right)) = (&lhs_ty, &rhs_ty)
                    && !matches!(op, BinaryOp::ShiftLeft | BinaryOp::ShiftRight)
                {
                    if left != right {
                        self.diagnostics.push(self.error(
                            "E0782",
                            format!(
                                "the operands of a bitwise operator on MVL vectors must have \
                                 the same width, found {left} and {right} bits"
                            ),
                            span,
                        ));
                        return Ty::Unknown;
                    }
                    return lhs_ty;
                }
                if matches!(op, BinaryOp::ShiftLeft | BinaryOp::ShiftRight)
                    && matches!(lhs_ty, Ty::Mvl(_))
                {
                    return lhs_ty;
                }
                if lhs_ty == Ty::Unknown || rhs_ty == Ty::Unknown {
                    Ty::Unknown
                } else if matches!(lhs_ty, Ty::Real) || matches!(rhs_ty, Ty::Real) {
                    Ty::Real
                } else {
                    Ty::Int
                }
            }
            // `===`/`!==` accept any kinds by design; `in`/`!in`
            // membership and the string-match operators stay unchecked
            // (v1).
            _ => Ty::Bool,
        }
    }

    /// A comparison of definitely incompatible kinds.
    fn check_comparison(&mut self, lhs: &Ty, rhs: &Ty, span: crate::ast::Span) {
        if !has_opinion(lhs) || !has_opinion(rhs) {
            return;
        }
        if compatible(lhs, rhs, self.types, self.names) {
            return;
        }
        // NULL compares against object kinds by design.
        if matches!(lhs, Ty::Void) || matches!(rhs, Ty::Void) {
            return;
        }
        self.diagnostics.push(self.error(
            "E0223",
            format!(
                "the comparison compares '{}' with '{}'",
                lhs.name(),
                rhs.name()
            ),
            span,
        ));
    }

    fn infer_unary(&mut self, op: UnaryOp, expr: &Expr, span: crate::ast::Span) -> Ty {
        let inner = self.infer(expr);
        match op {
            UnaryOp::Not => {
                self.check_not_kind(&inner, span);
                Ty::Bool
            }
            UnaryOp::Negate | UnaryOp::Plus => {
                if has_opinion(&inner) && !numeric(&inner) {
                    self.diagnostics.push(self.error(
                        "E0223",
                        format!(
                            "the sign operator applies to '{}' — a number is required",
                            inner.name()
                        ),
                        span,
                    ));
                }
                if inner == Ty::Unknown {
                    Ty::Unknown
                } else if matches!(inner, Ty::Real) {
                    Ty::Real
                } else {
                    Ty::Int
                }
            }
            UnaryOp::BitNot => {
                if has_opinion(&inner) && !numeric(&inner) {
                    self.diagnostics.push(self.error(
                        "E0223",
                        format!("'~' applies to '{}' — a number is required", inner.name()),
                        span,
                    ));
                }
                if inner == Ty::Unknown {
                    Ty::Unknown
                } else if matches!(inner, Ty::Mvl(_)) {
                    inner
                } else {
                    Ty::Int
                }
            }
        }
    }

    /// `%{a, b, ...}`: every operand needs a known width (an MVL vector, a
    /// sized based literal or a `bool`); the result is a vector of the
    /// summed width. An operand of unknown kind makes the width unknown.
    fn infer_bit_concat(&mut self, items: &[Expr], span: crate::ast::Span) -> Ty {
        let mut total = Some(0usize);
        for item in items {
            let mut inner = item;
            while let Expr::Paren { expr, .. } = inner {
                inner = expr;
            }
            let width = if let Expr::BitLiteral { text, .. } = inner
                && let Ok(vector) = crate::numeral::parse_based_vector(text)
            {
                Some(vector.width())
            } else {
                match self.infer(item) {
                    Ty::Mvl(width) => Some(width),
                    Ty::Bool => Some(1),
                    Ty::Unknown => None,
                    other => {
                        self.diagnostics.push(self.error(
                            "E0783",
                            format!(
                                "a bit concatenation operand needs a known width, but this is '{}'",
                                other.name()
                            ),
                            item.span(),
                        ));
                        None
                    }
                }
            };
            total = total.zip(width).map(|(sum, width)| sum + width);
        }
        match total {
            Some(sum) if sum > crate::numeral::MAX_WIDTH => {
                self.diagnostics.push(self.error(
                    "E0784",
                    format!(
                        "the bit concatenation is wider than {} bits",
                        crate::numeral::MAX_WIDTH
                    ),
                    span,
                ));
                Ty::Unknown
            }
            Some(sum) if sum > 0 => Ty::Mvl(sum),
            _ => Ty::Unknown,
        }
    }

    fn check_not_kind(&mut self, kind: &Ty, span: crate::ast::Span) {
        if has_opinion(kind) && !matches!(kind, Ty::Bool | Ty::Int | Ty::Enum(_)) {
            self.diagnostics.push(self.error(
                "E0223",
                format!("'not' applies to '{}' — a boolean is required", kind.name()),
                span,
            ));
        }
    }

    fn check_logical_kind(&mut self, kind: &Ty, span: crate::ast::Span) {
        if has_opinion(kind) && !matches!(kind, Ty::Bool | Ty::Int | Ty::Enum(_)) {
            self.diagnostics.push(self.error(
                "E0223",
                format!(
                    "the logical operator's operand is '{}' — a boolean is required",
                    kind.name()
                ),
                span,
            ));
        }
    }
}

/// A call of a unit or port attribute whose constraint value is a word.
fn reads_attribute(expr: &Expr) -> bool {
    matches!(expr, Expr::Call { callee, .. }
    if matches!(&**callee, Expr::MemberAccess { name, .. }
        if matches!(name.as_str(), "edge" | "delayed" | "pack_options" | "per_inst_cover")))
}

/// The list routines whose arguments are evaluated once per item.
fn is_item_routine(name: &str) -> bool {
    crate::builtins::is_list_predicate(name)
        || matches!(
            name,
            "apply"
                | "split"
                | "sum"
                | "product"
                | "average"
                | "min"
                | "max"
                | "min_value"
                | "max_value"
                | "min_index"
                | "max_index"
                | "all_different"
                | "unique"
                | "sort"
        )
}

fn type_name_of(ty: &Ty) -> &str {
    match ty {
        Ty::Object(name) => name,
        _ => "",
    }
}

/// Registered statics are owned by source declaration, not by each
/// inherited/when-view copy. Match provenance even if elaboration rewrote a
/// type expression in the copied member.
fn registered_static_member<'a, T>(
    elaborated: &'a Elaborated,
    registry: &BTreeMap<String, Vec<T>>,
    mut owner: &'a str,
    matches: impl Fn(&T) -> bool,
) -> bool {
    for _ in 0..64 {
        if registry
            .get(owner)
            .is_some_and(|entries| entries.iter().any(&matches))
        {
            return true;
        }
        let Some(base) = elaborated
            .names
            .composed_type_index(owner)
            .and_then(|index| elaborated.types.get(index))
            .and_then(|ty| ty.base.as_deref())
        else {
            return false;
        };
        owner = base;
    }
    false
}

/// One field's init value against its declared type (6.9.1/6.9.4).
fn check_field_init(checker: &mut TypeChecker, field: &crate::ast::Field) {
    checker.new_frame();
    checker.check_type_expr(&field.ty);
    let Some(init) = &field.init else {
        return;
    };
    let target = checker.type_of(&field.ty);
    let value = checker.infer_with_hint(Some(target.clone()), init);
    checker.check_assignable(&value, &target, init.span(), "field init value");
    checker.check_store_width(init, &field.ty);
}

/// An extension can omit result/parameter annotations supplied by its
/// declaration. Explicit annotations retain their own conservative kinds.
fn check_method<'a>(
    checker: &mut TypeChecker<'a>,
    method: &'a MethodDecl,
    prototype: &'a MethodDecl,
) {
    checker.return_ty = method
        .return_type
        .as_ref()
        .or(prototype.return_type.as_ref());
    checker.new_frame();
    for (index, parameter) in method.params.iter().enumerate() {
        let written = parameter
            .ty
            .as_ref()
            .or_else(|| {
                prototype
                    .params
                    .get(index)
                    .and_then(|parameter| parameter.ty.as_ref())
            })
            .map(|ty| checker.type_of(ty));
        let key = (method.name.clone(), index);
        let seed = checker
            .seeds
            .get(&key)
            .filter(|_| written.is_none())
            .cloned();
        let is_seeded = seed.is_some();
        let ty = written.or(seed).unwrap_or(Ty::Unknown);
        let id = checker.bind_local(&parameter.name, parameter.name_span, ty);
        if is_seeded {
            checker.seeded.insert(id, key);
        }
        let declared = parameter.ty.as_ref().or_else(|| {
            prototype
                .params
                .get(index)
                .and_then(|parameter| parameter.ty.as_ref())
        });
        if let Some(declared) = declared {
            checker.declared.insert(id, declared.clone());
        }
    }
    if let Some(ty) = checker.return_ty
        && !method.params.iter().any(|p| p.name == "result")
    {
        let id = checker.uses.predefined(BindingKind::Predefined, "result");
        checker.kinds.insert(id, checker.type_of(ty));
        checker.declared.insert(id, ty.clone());
        checker.frame.define("result", id);
    }
    // The sampling event may name a parameter.
    if let Some(event) = &method.tcm_event {
        checker.use_event(event);
    }
    // Bind every parameter before checking dependent annotation expressions;
    // even physically later parameters shadow owner fields.
    for parameter in &method.params {
        if let Some(ty) = &parameter.ty {
            checker.check_type_expr(ty);
        }
    }
    if let Some(ty) = &method.return_type {
        checker.check_type_expr(ty);
    }
    checker.check_body(&method.body);
    checker.return_ty = None;
}

/// Check effective Boolean options with the same binding frames as the
/// sampler (14.2-14.5). Source names are locals only in effect predicates;
/// `when` reads the owner, and instance visibility also binds `inst`.
fn check_coverage_options<'a>(
    checker: &mut TypeChecker<'a>,
    owner: &'a ElaboratedType,
    kinds: &BTreeMap<String, BTreeMap<String, Ty>>,
) {
    let mut seen = std::collections::BTreeSet::new();
    for group in &owner.covers {
        if !seen.insert(&group.name) {
            continue;
        }
        let Ok(options) = crate::coverage::group_options(owner, &group.name) else {
            continue; // Structural errors already belong to elaboration.
        };
        checker.new_frame();
        checker.check_coverage_boolean(options.when.as_ref(), "when");
        if let Some(scope) = &options.unit_scope {
            checker.bind_inst(scope);
        }
        checker.check_coverage_boolean(options.instance_no_collect.as_ref(), "instance_no_collect");
        for item in owner
            .covers
            .iter()
            .filter(|decl| decl.name == group.name)
            .flat_map(|decl| &decl.items)
        {
            let Ok(item_options) = crate::coverage::item_options(item) else {
                continue;
            };
            checker.new_frame();
            checker.check_coverage_boolean(item_options.when.as_ref(), "when");
            if let Some(scope) = &options.unit_scope {
                checker.bind_inst(scope);
            }
            checker.check_coverage_boolean(
                item_options.instance_no_collect.as_ref(),
                "instance_no_collect",
            );

            // Ignore/illegal frames have no owner receiver. Basic item
            // aliases shadow owner fields; derived inputs bind only their
            // participating basic sources, with prev_ snapshots for a
            // transition. Composite-valued inputs remain unknown.
            checker.me_type = None;
            checker.new_frame();
            for (name, span) in &item.names {
                let kind = kinds
                    .get(&group.name)
                    .and_then(|group| group.get(name))
                    .cloned()
                    .unwrap_or(Ty::Unknown);
                checker.bind_local(name, *span, kind.clone());
                if item.kind == crate::ast::CoverItemKind::Transition {
                    checker.bind_local(&format!("prev_{name}"), *span, kind);
                }
            }
            // The evaluator inserts the implicit unit after source
            // bindings, even if a basic item itself was named inst.
            if let Some(scope) = &options.unit_scope {
                checker.bind_inst(scope);
            }
            for (name, expr) in [
                ("ignore", &item_options.ignore),
                ("illegal", &item_options.illegal),
            ] {
                checker.check_coverage_boolean(expr.as_ref(), name);
            }
            for (name, expr) in [
                ("instance_ignore", &item_options.instance_ignore),
                ("instance_illegal", &item_options.instance_illegal),
            ] {
                checker.check_coverage_boolean(expr.as_ref(), name);
            }
            checker.me_type = Some(&owner.name);
        }
    }
}

/// Bind the names written as coverage option values that the type rules do
/// not parse: constant options such as `at_least` and `ranges`, and the
/// predicates of options elaboration rejected.
fn bind_coverage_values<'a>(checker: &mut TypeChecker<'a>, owner: &'a ElaboratedType) {
    for group in &owner.covers {
        for options in &group.options {
            checker.bind_option_values(None, options);
        }
        for item in &group.items {
            checker.bind_option_values(Some(item), &item.using);
        }
    }
}

/// The type-check pass over every composed type's members — method
/// bodies, field init values, `keep` constraints, `on` bodies and
/// coverage items and effective Boolean options (14.2-14.5). The
/// `when` blocks' members are checked through their synthesized
/// when-view types (which carry the block's fields as ordinary fields,
/// so sibling access resolves). The diagnostics join the elaboration
/// diagnostics (the CLI prints both).
pub fn check_types(elaborated: &Elaborated) -> Vec<Diagnostic> {
    run(elaborated).diagnostics
}

/// The typed form of every composed body (TS-02).
pub fn infer_program(elaborated: &Elaborated) -> TypedProgram {
    let checker = run(elaborated);
    TypedProgram {
        exprs: checker.typed,
        parameters: checker.seeds,
    }
}

/// Run the pass, then again while the calls change what is known about
/// untyped parameters, so a kind can travel through several methods.
fn run(elaborated: &Elaborated) -> TypeChecker<'_> {
    let mut seeds = CallKinds::new();
    let infer_parameters = can_infer_parameters(elaborated);
    let mut reassigned = BTreeSet::new();
    for _ in 0..4 {
        let checker = walk(elaborated, seeds.clone());
        reassigned.extend(checker.reassigned.iter().cloned());
        let next: CallKinds = if infer_parameters {
            checker
                .calls
                .iter()
                .filter(|(key, kind)| {
                    // NULL alone does not identify a reference type.
                    !matches!(kind, Ty::Unknown | Ty::Void)
                        && !checker.open_calls.contains(&key.0)
                        && !reassigned.contains(*key)
                })
                .map(|(key, kind)| (key.clone(), kind.clone()))
                .collect()
        } else {
            CallKinds::new()
        };
        if next == seeds {
            return checker;
        }
        seeds = next;
    }
    // No fixed point: claim nothing.
    walk(elaborated, CallKinds::new())
}

/// A method port or an interface calls a method without naming it at the
/// call, so the calls in sight do not cover every argument.
fn can_infer_parameters(elaborated: &Elaborated) -> bool {
    let untyped = elaborated
        .types
        .iter()
        .flat_map(|ty| &ty.methods)
        .chain(elaborated.static_methods.values().flatten())
        .any(|method| method.params.iter().any(|param| param.ty.is_none()));
    untyped
        && elaborated
            .types
            .iter()
            .all(|ty| ty.implements.is_empty() && ty.ports.is_empty())
}

/// The binding of every value use in the composed bodies (TS-01), as the
/// type pass takes it.
pub fn bind_value_uses(elaborated: &Elaborated) -> UseTable {
    let mut uses = run(elaborated).uses;
    uses.add_declaration_uses(&elaborated.names);
    uses
}

fn walk(elaborated: &Elaborated, seeds: CallKinds) -> TypeChecker<'_> {
    let mut checker = TypeChecker::new(elaborated);
    checker.seeds = seeds;
    for t in &elaborated.types {
        checker.me_type = Some(&t.name);
        checker.return_ty = None;
        if let Some(ty) = &t.underlying {
            checker.check_type_expr(ty);
        }
        for field in &t.fields {
            if field.is_static {
                // The registry owns these entries, including inherited copies.
                if registered_static_member(
                    elaborated,
                    &elaborated.static_fields,
                    &t.name,
                    |entry| entry.name == field.name && entry.name_span == field.name_span,
                ) {
                    continue;
                }
                checker.me_type = None; // Unregistered/template static context stays conservative.
                check_field_init(&mut checker, field);
                checker.me_type = Some(&t.name);
            } else {
                check_field_init(&mut checker, field);
            }
        }
        for constraint in &t.constraints {
            checker.new_frame();
            checker.bind_constraint_words(constraint);
            checker.by_spelling = matches!(&constraint.expr, Expr::Call { callee, .. }
                if matches!(&**callee, Expr::Ident { name, .. } if name == "bind"));
            let calls = |names: &[&str]| crate::interp::expr_calls_any(&constraint.expr, names);
            checker.attribute_words = if calls(&["pack_options", "per_inst_cover"]) {
                &["DEFAULT", "YES", "NO"]
            } else if calls(&["edge"]) {
                &["change", "rise", "fall", "any_change"]
            } else {
                &[]
            };
            checker.infer(&constraint.expr);
            checker.by_spelling = false;
            checker.attribute_words = &[];
        }
        check_event_declarations(&mut checker, t);
        let mut coverage_kinds = BTreeMap::<String, BTreeMap<String, Ty>>::new();
        for group in &t.covers {
            for item in &group.items {
                if item.kind != crate::ast::CoverItemKind::Item {
                    continue;
                }
                // Like the sampler, resolve an item without an explicit
                // expression to its owner's field. Item names do not
                // introduce locals for other sampled expressions.
                checker.new_frame();
                let (value, span) = if let Some(expr) = &item.expr {
                    (checker.infer(expr), expr.span())
                } else if let Some((name, span)) = item.names.first() {
                    checker.bind_item_field(name, *span);
                    (checker.me_field(name).unwrap_or(Ty::Unknown), *span)
                } else {
                    continue;
                };
                if let Some(ty) = &item.ty {
                    checker.check_type_expr(ty);
                    let target = checker.type_of(ty);
                    checker.check_assignable(&value, &target, span, "coverage item");
                }
                if let Some((name, _)) = item.names.first() {
                    let kind = item
                        .ty
                        .as_ref()
                        .map(|ty| checker.type_of(ty))
                        .unwrap_or(value);
                    coverage_kinds
                        .entry(group.name.clone())
                        .or_default()
                        .insert(name.clone(), kind);
                }
            }
        }
        for group in &t.covers {
            checker.new_frame();
            checker.use_event(&group.event);
        }
        check_coverage_options(&mut checker, t, &coverage_kinds);
        bind_coverage_values(&mut checker, t);
        for on in &t.ons {
            checker.new_frame();
            if on.is_static || on.type_qualified.is_some() {
                if registered_static_member(elaborated, &elaborated.static_ons, &t.name, |entry| {
                    entry.path == on.path
                        && entry.span == on.span
                        && entry.type_qualified == on.type_qualified
                }) {
                    continue;
                }
                checker.me_type = None;
                checker.check_body(&on.body);
                checker.me_type = Some(&t.name);
            } else {
                checker.check_on_events(on);
                checker.check_body(&on.body);
            }
        }
        for rule in &t.expects {
            checker.event_span = Some(rule.span);
            checker.new_frame();
            checker.check_temporal(&rule.te);
            checker.new_frame();
            checker.check_body(&rule.else_body);
        }
        for method in &t.methods {
            if let Some(event) = &method.tcm_event {
                checker.new_frame();
                // `check_method` binds the uses, once the parameters are.
                checker.dry_run = true;
                checker.check_event_expr(event, method.name_span);
                checker.dry_run = false;
            }
            if method.is_static {
                if registered_static_member(
                    elaborated,
                    &elaborated.static_methods,
                    &t.name,
                    |entry| entry.name == method.name && entry.span == method.span,
                ) {
                    continue;
                }
                checker.me_type = None;
                check_method(&mut checker, method, method);
                checker.me_type = Some(&t.name);
            } else {
                let prototype = checker
                    .names
                    .composed_prototype_index(&t.name, &method.name)
                    .and_then(|position| t.methods.get(position))
                    .unwrap_or(method);
                check_method(&mut checker, method, prototype);
            }
        }
    }
    checker.me_type = None;
    // The runtime initializes the static store with no receiver or bare-name
    // static context. Qualified references are still available.
    for (owner, fields) in &elaborated.static_fields {
        checker.initializing = Some(owner);
        for field in fields {
            check_field_init(&mut checker, field);
        }
    }
    checker.initializing = None;
    for (owner, methods) in &elaborated.static_methods {
        checker.static_context = Some(owner);
        for method in methods {
            let prototype = checker.static_method(owner, &method.name).unwrap_or(method);
            check_method(&mut checker, method, prototype);
        }
    }
    for (owner, ons) in &elaborated.static_ons {
        checker.static_context = Some(owner);
        for on in ons {
            checker.new_frame();
            checker.check_on_events(on);
            checker.check_body(&on.body);
        }
    }
    checker.static_context = None;
    checker
}

/// The dotted segments of an event written as an expression; `false` for
/// forms that are not a plain path (calls, indexes and the like).
fn event_segments(expr: &Expr, path: &mut Vec<String>) -> bool {
    match expr {
        Expr::Paren { expr, .. } => event_segments(expr, path),
        Expr::Ident { name, .. } => {
            path.push(name.clone());
            true
        }
        Expr::MemberAccess { object, name, .. } => {
            let plain = event_segments(object, path);
            path.push(name.clone());
            plain
        }
        Expr::StaticAccess {
            type_name, member, ..
        } => {
            path.push(format!("{type_name}::{member}"));
            true
        }
        _ => false,
    }
}

/// Event definitions of one composed type: `E0742` for a repeated
/// declaration that does not say `is only`, and `E0740` for the events its
/// triggers sample.
fn check_event_declarations<'a>(checker: &mut TypeChecker<'a>, t: &'a ElaboratedType) {
    for (position, event) in t.events.iter().enumerate() {
        let overrides = event
            .trigger
            .as_ref()
            .is_some_and(|trigger| trigger.modifier.as_deref() == Some("only"));
        // `when` views may combine sibling declarations of one name.
        let repeated = t.when_of.is_empty()
            && !overrides
            && t.events[..position]
                .iter()
                .any(|earlier| earlier.name == event.name && earlier.is_static == event.is_static);
        if repeated {
            let message = format!("duplicate event '{}' in '{}'", event.name, t.name);
            checker.report_once("E0742", message, event.name_span);
        }
        for item in event.trigger.iter().flat_map(|trigger| &trigger.items) {
            checker.check_event_path(&item.path, event.span);
            if let [name] = item.path.as_slice() {
                let target = checker.event_target(name);
                checker.record(name, event.span, target);
            }
            if let Some(condition) = &item.condition {
                checker.bind_only(condition);
            }
        }
    }
}

/// The value of a slice bound that is a plain integer literal.
fn constant_bound(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::IntLiteral { text, .. } => text.replace('_', "").parse().ok(),
        Expr::Paren { expr, .. } => constant_bound(expr),
        _ => None,
    }
}

/// The vector type of a based literal read at its declared width.
fn literal_vector_ty(expr: &Expr) -> Option<Ty> {
    match expr {
        Expr::Paren { expr, .. } => literal_vector_ty(expr),
        Expr::BitLiteral { text, .. } if !text.starts_with("0c") && !text.starts_with("0C") => {
            crate::numeral::parse_based_vector(text)
                .ok()
                .map(|vector| Ty::Mvl(vector.width()))
        }
        _ => None,
    }
}
