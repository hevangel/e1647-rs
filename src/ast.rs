//! Typed AST for the parsed subset of the e language.
//!
//! The subset covers `struct` / `unit` / `extend` / `type` declarations with
//! fields (single names and name groups), `like` inheritance clauses, `keep`
//! constraint expressions, enumeral type declarations, `when` subtype
//! members, and methods with parameter lists and statement bodies (including
//! `while`/`break`/`continue`). The 2019 `interface` declaration (clause
//! 6.13) is represented with kind [`DeclarationKind::Interface`]: its
//! members are method *signatures* (body-less [`MethodDecl`]s), and the
//! `implementing` clause of structs, units and extends is recorded on
//! [`Declaration::implements`]. Temporal expressions, events and coverage
//! are later milestones and not representable here.

use crate::lexer::Position;

pub type Span = (Position, Position);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclarationKind {
    Struct,
    Unit,
    Extend,
    /// `type name: [A, B, C];` — its members are [`Member::Enumeral`].
    Type,
    /// `template numeric_type name of (params): impl-struct of (...);`
    /// (clause 8.4) — the declaration form of the 2019 template numeric
    /// types. Recorded with the impl-struct reference in
    /// [`Declaration::underlying`]; instances materialize at
    /// monomorphization with their parameters substituted. The
    /// numeric_type operator machinery itself is a later milestone
    /// (the migration plan's T7.1).
    NumericType,
    /// `method_type name(params) [: type];` (clause 9.13): a named
    /// method signature that `method_port` declarations reference. The
    /// signature is the declaration's single body-less
    /// [`Member::Method`].
    MethodType,
    /// `[package] interface name [like base, ...] { signature; ... }`
    /// (clause 6.13): a named collection of method signatures. No object
    /// is *of* an interface type; a value of interface type points at an
    /// instance whose type implements the interface, or is NULL.
    Interface,
    /// `[package] [repeatable] annotation @name { member; ... }`
    /// (clause 35.2): a struct-like type in the type namespace whose
    /// members carry review/development metadata. Restrictions (only
    /// fields and methods, scalar/string/set field types, no extension
    /// or inheritance) are checked in [`crate::check`]; the `repeatable`
    /// flag governs how many attachments of the type one entity may
    /// carry (clause 35.3, checked in [`crate::check`] as `E0139`).
    Annotation {
        repeatable: bool,
    },
}

/// One formal parameter of a template declaration (clauses 8.2, 8.5):
/// a type parameter `<[tag']type[: category]>` or — 2019 clause 8.5.2 —
/// a value parameter `<[tag']exp>: scalar-type`, each with an optional
/// default (defaults only for trailing parameters, 8.5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateParam {
    /// The raw parameter text between the angle brackets (`type`,
    /// `key'type`, `depth'exp`) — the spelling the body's
    /// [`TypeExpr::Formal`] and [`Expr::Formal`] references use.
    pub name: String,
    pub name_span: Span,
    /// The parameter's type category: the 2016 in-bracket word
    /// (`<key'scalar>` → `scalar`) or the 2019 `: category` suffix
    /// (8.5.3). `None` for a plain `<tag'type>` — no constraint.
    pub category: Option<String>,
    pub kind: TemplateParamKind,
    pub default: Option<TemplateDefault>,
}

/// The kind of one [`TemplateParam`] (clauses 8.2, 8.5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateParamKind {
    /// `<tag'type[: category]>` — the actual is a type.
    Type,
    /// `<tag'exp>: scalar-type` — the actual is a constant expression of
    /// the scalar type, substituted as a constant where a constant
    /// expression of that type is expected (8.5.2).
    Value {
        /// The parameter's scalar type (numeric, enum, bool; the parser
        /// accepts scalar-shaped spellings and the well-formedness pass
        /// rejects a custom numeric subtype with E0126).
        scalar: TypeExpr,
    },
}

/// The default of one [`TemplateParam`] (8.5.4): a type default on a
/// type parameter, a constant-expression default on a value parameter.
/// A default may reference earlier parameters of either kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateDefault {
    Type(TypeExpr),
    Value(Expr),
}

/// `template extend name of (entries) [implementing I, ...]
/// [conditions { ... }] { members }` (clause 8.6): the parameter-list
/// entries of a template extension. Each entry either binds the
/// instance's actual to a formal of the extension's own (a parameter
/// form) or constrains the match to one concrete type / constant value.
/// The tags of the parameter forms may differ from the declaration's;
/// the extension body uses its own tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateExtendSpec {
    pub entries: Vec<TemplateExtendEntry>,
}

/// One entry of a [`TemplateExtendSpec`]'s parameter list (clause 8.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateExtendEntry {
    /// `<tag'type[: category]>` — binds the actual type; a category
    /// constrains it (8.5.3's bounding criteria).
    TypeParam {
        name: String,
        category: Option<String>,
    },
    /// `<tag'exp>: scalar-type` — binds the actual value, which must be
    /// a constant of the scalar type.
    ValueParam { name: String, scalar: TypeExpr },
    /// A concrete `type-name` the actual must render to exactly.
    Concrete(TypeExpr),
    /// A `constant-value` the actual must equal.
    Constant(Expr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub kind: DeclarationKind,
    pub name: String,
    pub name_span: Span,
    /// `type name: <type>;` — a scalar/list type declaration (clause 5):
    /// the underlying representation, recorded only. Distinct-type
    /// semantics over it are a later milestone.
    pub underlying: Option<TypeExpr>,
    /// `type name: <scalar> [low..high];` — the range qualification of a
    /// numeric subtype declaration (clause 5.2.3.1), recorded only. The
    /// well-formedness check rejects subtypes of `longint`/`longuint`
    /// (E0207); the range does not narrow values yet.
    pub subtype_range: Option<(Expr, Expr)>,
    /// `template struct name of <params> { .. }` (clause 8): the formal
    /// parameters — type and value parameters — recorded. Instantiation
    /// (monomorphization) substitutes them into the instance's body.
    pub template_params: Vec<TemplateParam>,
    /// `conditions { bool-exp; ... }` (clause 8.5.3) of a template
    /// declaration: constant expressions over the value parameters each
    /// instance's actuals must satisfy. Violations are reported at the
    /// instantiation site (E0314); a `template extend`'s failing
    /// conditions mean the extension does not apply.
    pub template_conditions: Vec<Expr>,
    /// `template extend name of (entries) [implementing ...]
    /// [conditions { ... }] { members };` (clause 8.6): a template
    /// extension declaration. Its members apply to the instances whose
    /// actuals match the entries, satisfy the categories and the
    /// conditions — elaboration applies them, not name composition.
    pub template_extend: Option<TemplateExtendSpec>,
    /// `package` visibility prefix recorded (clause 22); not enforced.
    pub packaged: bool,
    /// `struct derived like base { .. }` inheritance clause. For
    /// template declarations the base name; the full parameterized base
    /// type is in [`Declaration::like_type`]. Interfaces record their
    /// (possibly several) bases in [`Declaration::bases`] and leave this
    /// empty.
    pub like: Option<String>,
    pub like_span: Option<Span>,
    /// `interface name like base1, base2, ... { .. }` (clause 6.13): the
    /// inherited interfaces, in written order. An interface includes all
    /// of their members. Only interfaces may appear here (checked in
    /// `check.rs`); the spans point at each base name for diagnostics.
    /// A template interface's bases may be parameterised over its
    /// parameters (`like I, J of <t'type>`, clause 8.3) — recorded as
    /// written and substituted at instantiation (8.7).
    pub bases: Vec<(TypeExpr, Span)>,
    /// `struct S [like B] implementing I1, I2, ... { .. }` and
    /// `extend S implementing I { .. }` (clause 6.3, 31.4): the
    /// implemented interfaces, in written order, as written — a
    /// template's `implementing` clause may be parameterised over its
    /// parameters (`implementing I of <t'type>`, clauses 8.2.3, 8.7),
    /// substituted at instantiation. Elaboration composes the per-type
    /// set (like-chain bases and extend blocks add to it); subtypes
    /// implement their base's interfaces.
    pub implements: Vec<TypeExpr>,
    /// `template struct t of <type> like container of <type> { .. }` —
    /// the parameterized base type, recorded (clause 8.5.2).
    pub like_type: Option<TypeExpr>,
    /// When-modifier prefixes of the declared/extended type
    /// (`extend imm cpu_instr_s`, `extend ACTIVE TX uart_agent_u`) —
    /// `value'id` pairs flattened to their modifier text. When-scoping of
    /// extensions is not modeled yet; the modifiers are recorded only.
    pub modifiers: Vec<String>,
    /// `@name(attr = const-exp, ...)` attachments written immediately
    /// before the declaration (clause 35.3), in written order. Recorded
    /// only — annotations have no effect on semantics (clause 35.1's
    /// intent: they are read by tooling, not by the language).
    pub annotations: Vec<Annotation>,
    pub members: Vec<Member>,
    pub span: Span,
}

/// One attached annotation `@name` or `@name(attr = const-exp, ...)`
/// (clause 35.3). The attribute values are recorded as written; they
/// are constant expressions whose evaluation belongs to the consumer,
/// not to the language kernel. Recorded on the declaration or member it
/// precedes; several annotations may precede one entity, and more than
/// one of the same type only if that type is `repeatable` (`E0139`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    /// The annotation type's name, without the `@`.
    pub name: String,
    /// `(attribute, value-as-written)` pairs, in written order.
    pub attrs: Vec<(String, Expr)>,
    /// From the `@` to the closing `)` (or the name's end when no
    /// attribute list is written).
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    Field(Field),
    Constraint(KeepConstraint),
    Method(MethodDecl),
    /// One enumerand of a `type` declaration.
    Enumeral(Enumeral),
    /// A `when <modifier> .. { members };` subtype member.
    When(WhenDecl),
    /// A `simple_port` member.
    Port(PortDecl),
    /// An `event` member.
    Event(EventDecl),
    /// An `on <event-path> { actions };` struct member (clause 11.2).
    On(OnDecl),
    /// A `cover <event> is { .. };` coverage group (clause 14.2) —
    /// recorded, not collected: the coverage data model is a later
    /// milestone.
    Cover(CoverGroupDecl),
    /// An `expect`/`assume` temporal property (clause 11.4) — recorded
    /// uninterpreted: the temporal-expression grammar (clause 12) and
    /// the evaluation engine are later milestones.
    Expect(ExpectDecl),
    /// `import a, b;` — recorded; no cross-file resolution yet.
    Import {
        names: Vec<String>,
        span: Span,
    },
    /// `define name value;` — a compile-time constant; the name resolves
    /// to the value's literal in the interpreter.
    Define {
        name: String,
        value: Option<Expr>,
        span: Span,
    },
    /// `define <name['category]> "match expression" as [computed] { body };`
    /// — a macro definition (clause 15.2/15.3). Recorded uninterpreted:
    /// the match-expression grammar (clause 15.4) and expansion are later
    /// milestones.
    Macro(MacroDecl),
}

impl Member {
    /// Record clause 35.3 annotations on the members a declaration
    /// produced. The attachment attaches to the DECLARATION (`a, b:
    /// uint;` is one declaration), so a name group's every field carries
    /// it. Members that cannot carry an annotation (the parser rejects
    /// attachments before them) are left unchanged.
    pub fn attach_annotations(&mut self, annotations: &[Annotation]) {
        if annotations.is_empty() {
            return;
        }
        let target = match self {
            Member::Field(field) => &mut field.annotations,
            Member::Constraint(constraint) => &mut constraint.annotations,
            Member::Method(method) => &mut method.annotations,
            Member::Event(event) => &mut event.annotations,
            Member::On(on) => &mut on.annotations,
            Member::Cover(cover) => &mut cover.annotations,
            Member::Expect(expect) => &mut expect.annotations,
            Member::Port(port) => &mut port.annotations,
            Member::Macro(macro_decl) => &mut macro_decl.annotations,
            Member::Enumeral(_)
            | Member::When(_)
            | Member::Import { .. }
            | Member::Define { .. } => {
                return;
            }
        };
        // Written order: the annotations written outermost come first.
        let existing = std::mem::take(target);
        *target = annotations.to_vec();
        target.extend(existing);
    }
}

/// A `when` subtype member: one or more `value'id` (or bare `id`) modifiers
/// followed by the members that apply under that subtype.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhenDecl {
    pub modifiers: Vec<SubtypeModifier>,
    pub members: Vec<Member>,
    pub span: Span,
}

/// One subtype modifier: `BUSY'kind` (the conventional form) or a bare
/// identifier. The reference grammar's `struct_type_modifier`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtypeModifier {
    pub value: String,
    pub value_span: Span,
    /// The identifier after `'`, e.g. `kind`.
    pub id: Option<(String, Span)>,
}

/// A subtype qualifier of a dot access (`p.red'good'x`, clause 4.17.3).
/// The same shape as a `when` block's [`SubtypeModifier`]: the resolution
/// matches a qualifier word against a synthesized when view's
/// discriminating (field id, value) pairs — a short word (`red`) may name
/// the pair's value (`red'color`) or, for a Boolean determinant, the pair's
/// field id (`good` for `TRUE'good`).
pub type WhenQualifier = SubtypeModifier;

/// Port direction of a [`PortDecl`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    In,
    Out,
    Inout,
}

/// An `event` member: `event name;` (explicitly emitted) or
/// `event name is <trigger>;` (e.g. `is fall(clk$) @sim`,
/// `is cycle @p_smp.clock_f`, `is @sys.any`). The trigger is stored as
/// written; edge scheduling is a later milestone. The `static event`
/// form (clause 11.1.4.1) belongs to the type itself — one occurrence,
/// emitted as `Type::name` — and is not legal inside a `when` subtype.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventDecl {
    pub name: String,
    pub name_span: Span,
    pub trigger: Option<EventTrigger>,
    /// `static event name;` — the event of the type itself (clause
    /// 11.1.4.1), not of an instance.
    pub is_static: bool,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

/// The `is …` trigger of an [`EventDecl`]: an optional `only`/`unexp`
/// modifier, the `cycle` keyword and one or more sampled items joined by
/// `or`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventTrigger {
    /// `only` / `unexp` modifier as written, if present.
    pub modifier: Option<String>,
    /// `cycle` keyword before the first item, if present.
    pub cycle: bool,
    pub items: Vec<EventTriggerItem>,
    /// A Boolean combination guarding the whole trigger (`is
    /// (fall(a) and true(b)) @clk`) — the joined sample conditions are
    /// stored in the items, the combination operator here: `and`, `or`,
    /// or `mixed` when the group joins its items with both.
    pub group_op: Option<String>,
    /// The positions in `items` that a group's `or` precedes; `and` binds
    /// tighter, so they separate the alternatives of the guard.
    pub or_before: Vec<usize>,
}

/// One sampled item of an [`EventTrigger`]: `@p_smp.clk` on its own or a
/// `change(cond) @sim`-style edge sample. Routine names (`rise`, `fall`,
/// `change`, `true`) are validated by the parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventTriggerItem {
    /// `rise` / `fall` / `change` / `true` for edge samples, absent for
    /// plain event attachments.
    pub routine: Option<String>,
    /// Dotted sampled path after `@`; the last segment may carry the HDL
    /// `$` suffix (`@off_p$`).
    pub path: Vec<String>,
    /// `rise(cond)`-style condition guarding this item, if any.
    pub condition: Option<Expr>,
}

/// A `simple_port` member: `name: inout simple_port of bit is instance;`.
/// The HDL location comes from a `keep name.hdl_path() == "path"`
/// constraint and is resolved during elaboration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortDecl {
    pub name: String,
    pub name_span: Span,
    pub direction: PortDirection,
    pub element: TypeExpr,
    /// `of <method_type>` of a `method_port` (9.13): the referenced
    /// `method_type` name and its span. `None` for simple and event
    /// ports.
    pub method_type: Option<(String, Span)>,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub name_span: Span,
    pub ty: TypeExpr,
    /// `%name` physical field (packing-relevant).
    pub physical: bool,
    /// `!name` do-not-generate field (skipped by `gen`).
    pub no_gen: bool,
    /// `~name` range-generated field (clause 6.9.7). Parsed here; the
    /// reduced-set generation semantics are the range-generation stage.
    pub range_gen: bool,
    /// `const name` prefix (clause 6.9.4): the field is initialised once
    /// — by its init value, in `init()`, or by `do_unpack()`.
    pub is_const: bool,
    /// `static name` prefix (clause 6.9.3): one shared occurrence per
    /// declaring type, existing with zero instances, created at
    /// declaration and initialised from the init value or the type
    /// default. Storage and access rules are the static-members stage
    /// (T2.1): the value lives in the interpreter's per-type static
    /// store, never in an instance.
    pub is_static: bool,
    /// `is instance` suffix (clause 9.2): a unit-typed field written
    /// with it is a unit instance of the tree, which generation
    /// generates below its parent (GEN-13); without it the field is a
    /// unit reference.
    pub is_instance: bool,
    /// `is inline` suffix (clause 6.9.8): a struct field generated in place;
    /// a unit-typed field may not carry it (GEN-18, `E0230`).
    pub is_inline: bool,
    /// `= init-value` suffix (clause 6.9.1/6.9.2), as written. Allowed
    /// only where a value is not generated (a `!` or `const` field, or
    /// a `static` field, whose value is created at declaration) and
    /// only for scalar/string/set fields or lists thereof; `check.rs`
    /// enforces the generated-field rule (E0211).
    pub init: Option<Expr>,
    /// `package name: ...;` / `protected name: ...;` / `private name:
    /// ...;` visibility prefix (clause 22), recorded only.
    pub visibility: Option<String>,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only. A name group's every field carries
    /// the attachment (the attachment precedes the declaration).
    pub annotations: Vec<Annotation>,
}

/// A `keep <expr>;` or `keep soft <expr>;` constraint. The expression is
/// stored as written; solving it is a later milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepConstraint {
    pub expr: Expr,
    pub is_soft: bool,
    /// `keep bind (port, hdl_kind);` — hierarchical HDL binding recorded
    /// as a `bind(a, b)` call. Skipped by identifier checking and by `gen`.
    pub is_bind: bool,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

/// A method member: `name(params): return_type is [also|first|only] { .. };`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDecl {
    pub name: String,
    pub name_span: Span,
    pub params: Vec<Param>,
    pub return_type: Option<TypeExpr>,
    /// `@event` suffix of a time-consuming method (TCM); the event
    /// expression as written (e.g. `@sys.any`, `@driver.clock`).
    pub tcm_event: Option<Expr>,
    /// `is also` / `is first` / `is only` extension modifier.
    pub modifier: Option<MethodModifier>,
    /// `static name(params) ...` prefix (clause 17.2.2): the method is
    /// called as `Type::name(...)` without an instance; `me` and the
    /// generation/check/message actions are not usable in it (E0215,
    /// E0216), and it can be extended only in the struct that declares
    /// it (E0309). A static method is not a TCM.
    pub is_static: bool,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only. An interface body's signatures
    /// carry them the same way.
    pub annotations: Vec<Annotation>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub name_span: Span,
    /// `name: type`; a bare `name` parameter (clause 17) has none and
    /// accepts anything.
    pub ty: Option<TypeExpr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodModifier {
    Also,
    First,
    Only,
}

/// A `define <name['category]> "match expression" as [computed] { body };`
/// macro definition (clause 15.2/15.3). The header's category is the
/// non-terminal type the macro returns (`exp`, `any`, ...); the match
/// expression and body are recorded as written — the body's raw tokens
/// are kept because simple macros expand them as a template and computed
/// macros run them as a parse-time action block, both later milestones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroDecl {
    pub name: String,
    pub name_span: Span,
    pub category: Option<String>,
    /// The match expression string as written (escapes preserved).
    pub pattern: String,
    /// `define ... as computed { ... };`
    pub computed: bool,
    /// `@name(...)` attachments written immediately before the macro
    /// definition (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    /// The braced body's raw tokens, without the enclosing braces.
    pub body: Vec<crate::lexer::Token>,
    pub span: Span,
}

/// An `on <event-path> { actions };` struct member (clause 11.2): the
/// actions run when the named event fires, in written order. Extending an
/// `on` member is a repeated declaration (the `is also` effect), so the
/// composed list is ordered. The clause's restriction — no
/// time-consuming actions or TCMs in the block — is not enforced here.
/// The static forms (2019 clause 11.2): `static on <event>` runs on a
/// static event of the context struct, and `on Type::event` names a
/// static event of another struct explicitly; both run with no `me`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDecl {
    /// The dotted event path (`reset_done`, `driver.clock`).
    pub path: Vec<String>,
    /// `static on <event>` — the static form of the block.
    pub is_static: bool,
    /// `on Type::event` — the type-qualified form: the struct the named
    /// static event belongs to.
    pub type_qualified: Option<String>,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// A `cover <event> is { .. };` coverage group (clause 14.2). The
/// sampling event is recorded; items, crosses and transitions are
/// recorded structurally, and every option clause (`using ...`) is kept
/// as raw tokens. The coverage model parses supported options with their
/// original spans; the type pass checks effective Boolean expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGroupDecl {
    pub name: String,
    pub name_span: Span,
    /// The sampling event expression as written.
    pub event: Expr,
    /// `cover name is empty;` — extendable empty group.
    pub empty: bool,
    /// `cover name is also { .. };` — a clause 14.6 extension of the
    /// group defined for the same event.
    pub is_also: bool,
    pub items: Vec<CoverItemDecl>,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    /// Group-level option entries that are not items, recorded as raw
    /// tokens (one entry per statement).
    pub options: Vec<Vec<crate::lexer::Token>>,
    pub span: Span,
}

/// One `item` / `transition` / `cross` entry of a coverage group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverItemDecl {
    /// `item` / `transition` / `cross`.
    pub kind: CoverItemKind,
    /// The item name; a cross carries the crossed names here.
    pub names: Vec<(String, Span)>,
    /// The optional declared type (`item name: uint (bits: 16) = ...`).
    pub ty: Option<TypeExpr>,
    /// The sampled expression (`= cur_trans.address`).
    pub expr: Option<Expr>,
    /// The `using ...` option clause as raw tokens, if present.
    pub using: Vec<crate::lexer::Token>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverItemKind {
    Item,
    Cross,
    Transition,
}

/// An `expect`/`assume` struct member (clause 11.4): the temporal
/// expression parses into the clause 12 grammar ([`TemporalExpr`]); the
/// `else` failure body parses as ordinary actions. Evaluation needs the
/// temporal engine — a later milestone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectDecl {
    /// `expect` or `assume` — simulation tools treat them alike; formal
    /// tools read them differently.
    pub kind: ExpectKind,
    /// The temporal expression.
    pub te: TemporalExpr,
    /// The `else` failure body (usually a `dut_error` call); empty when
    /// absent — the default failure reports the rule name.
    pub else_body: Vec<Stmt>,
    /// `@name(...)` attachments written immediately before the member
    /// (clause 35.3), recorded only.
    pub annotations: Vec<Annotation>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpectKind {
    Expect,
    Assume,
}

/// One enumerand of a `type` declaration, with its optional explicit value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enumeral {
    pub name: String,
    pub name_span: Span,
    pub value: Option<Expr>,
}

/// A statement in a method body. The subset covers local variable
/// declarations, assignments, expression statements (including method
/// calls), `return`, braced `if`/`else`, `while` loops with `break`/
/// `continue`, `print` and `gen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    VarDecl {
        name: String,
        name_span: Span,
        /// `var x: t ...` declares the type; `var x := e ...` infers it
        /// (clause 18) — `None` with a mandatory initializer.
        ty: Option<TypeExpr>,
        init: Option<Expr>,
        span: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    /// `field rgf= exp;` (clause 18.6): assign a concrete value to an
    /// already-generated range-generated (`~`) field (clause 6.9.7). The
    /// value must belong to the field's generated reduced set (10.3.13),
    /// else a run-time diagnostic; the target must be a range-generated
    /// field at all, else the well-formedness pass reports `E0130`. No
    /// automatic width cast: a value that does not fit the field is
    /// simply outside the set.
    RgfAssign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    ExprStmt {
        expr: Expr,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Option<Vec<Stmt>>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `repeat [do] { body } until cond;` — the do-while loop (clause
    /// 20.2.3): the body executes at least once, then repeatedly until
    /// `cond` is TRUE.
    RepeatUntil {
        body: Vec<Stmt>,
        cond: Expr,
        span: Span,
    },
    Break {
        span: Span,
    },
    Continue {
        span: Span,
    },
    Print {
        exprs: Vec<Expr>,
        span: Span,
    },
    Gen {
        expr: Expr,
        span: Span,
    },
    /// `stop_run();` — ends the simulation run.
    StopRun {
        span: Span,
    },
    /// `do <item-field>;` — execute one sequence item inside a sequence
    /// body with optional constraints on the generated item.
    /// Scheduling the item through the sequencer handshake is a later
    /// milestone; execution currently generates the item in place.
    SeqDo {
        item: String,
        keeping: Vec<KeepConstraint>,
        span: Span,
    },
    /// `check [<name>] that <cond> else { .. }`: on a false condition
    /// the else body runs (usually a `dut_error` call, which reports the
    /// failure under the check's effect) and the failure counts once;
    /// the optional name is the handle `set_check_by_name` matches.
    Check {
        name: Option<String>,
        condition: Expr,
        else_body: Vec<Stmt>,
        span: Span,
    },
    /// `for each in list do { .. };` binds `it` to each element;
    /// `for each (m) in list do { .. };` binds `m` instead;
    /// `for each <type> (m) in list` records the element type filter;
    /// `for each (m) using index (idx) in list` also binds `idx` to the
    /// element position, with the `using` expression recorded; `in
    /// reverse list` iterates in reverse order.
    ForEach {
        var: Option<String>,
        type_filter: Option<String>,
        index_var: Option<String>,
        using: Option<Expr>,
        reversed: bool,
        list: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `for i from a to b { .. };` — inclusive bounds; `down to` counts
    /// down (`down: true`).
    ForTo {
        var: String,
        from: Expr,
        to: Expr,
        down: bool,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `wait cycle;` / `wait [n];` / `wait [n] * cycle;` — advances
    /// simulation time by the evaluated cycle count.
    Wait {
        cycles: Expr,
        span: Span,
    },
    /// `wait @event;`, `wait {..} @clk;`, `wait [n]*@event;`,
    /// `wait until <te>;` — a temporal wait (clause 13.2.4; `until` is
    /// readability-only): suspends until the temporal expression
    /// succeeds (12.3.2) over the run's event log, under the wait
    /// budget.
    WaitTemporal {
        te: TemporalExpr,
        span: Span,
    },
    /// `sync;` / `sync <te>;` — a synchronization action (13.2.3): the
    /// bare form suspends for one occurrence of the default sampling
    /// event; the TE form behaves like the temporal wait.
    Sync {
        te: Option<TemporalExpr>,
        span: Span,
    },
    /// `emit <target>;` — fires an event.
    Emit {
        target: Expr,
        span: Span,
    },
    /// `start <call>;` — starts a TCM. Executed inline (synchronously)
    /// with a shared cycle budget in this milestone; event-triggered
    /// suspension is a later milestone.
    Start {
        call: Expr,
        span: Span,
    },
    /// `compute <call>;` — calls a TCM and runs it to completion before
    /// continuing (clause 13). Without TCM suspension, execution is the
    /// same inline call as `start`.
    Compute {
        call: Expr,
        span: Span,
    },
    /// `case expr { val: {..}; [a, b]: {..}; default: {..}; };`
    Case {
        scrutinee: Expr,
        /// Each arm carries its alternative expressions (one or more).
        arms: Vec<(Vec<Expr>, Vec<Stmt>)>,
        default: Option<Vec<Stmt>>,
        span: Span,
    },
}

impl Stmt {
    pub fn span(&self) -> Span {
        match self {
            Stmt::VarDecl { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::RgfAssign { span, .. }
            | Stmt::ExprStmt { span, .. }
            | Stmt::Return { span, .. }
            | Stmt::If { span, .. }
            | Stmt::While { span, .. }
            | Stmt::RepeatUntil { span, .. }
            | Stmt::Break { span }
            | Stmt::Continue { span }
            | Stmt::Print { span, .. }
            | Stmt::Gen { span, .. }
            | Stmt::StopRun { span }
            | Stmt::SeqDo { span, .. }
            | Stmt::Check { span, .. }
            | Stmt::ForEach { span, .. }
            | Stmt::ForTo { span, .. }
            | Stmt::Wait { span, .. }
            | Stmt::WaitTemporal { span, .. }
            | Stmt::Sync { span, .. }
            | Stmt::Emit { span, .. }
            | Stmt::Start { span, .. }
            | Stmt::Compute { span, .. }
            | Stmt::Case { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarBase {
    Uint,
    Int,
    /// Signed 64-bit (Table 17, clause 5.2.3.1). Not the same type as
    /// `int(bits: 64)` — the two differ in expression sizing and
    /// arithmetic rules (the T7.4 milestone; not modeled yet).
    Longint,
    /// Unsigned 64-bit (Table 17, clause 5.2.3.1). Not the same type as
    /// `uint(bits: 64)` — see [`ScalarBase::Longint`].
    Longuint,
    Bit,
    Byte,
    Nibble,
    Time,
    Bool,
    Real,
    String,
}

impl ScalarBase {
    /// The predefined scalar base named by a type word. `int`, `uint` and
    /// friends lex as keywords; `longint`/`longuint` are Table 17 names
    /// that lex as identifiers and reach here from the identifier branch
    /// of the type grammar (the reference grammar treats type names as
    /// identifiers, so they are deliberately not in the lexer's
    /// [`crate::lexer::KEYWORDS`]).
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "uint" => Self::Uint,
            "int" => Self::Int,
            "longint" => Self::Longint,
            "longuint" => Self::Longuint,
            "bit" => Self::Bit,
            "byte" => Self::Byte,
            "nibble" => Self::Nibble,
            "time" => Self::Time,
            "bool" => Self::Bool,
            "real" => Self::Real,
            "string" => Self::String,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Uint => "uint",
            Self::Int => "int",
            Self::Longint => "longint",
            Self::Longuint => "longuint",
            Self::Bit => "bit",
            Self::Byte => "byte",
            Self::Nibble => "nibble",
            Self::Time => "time",
            Self::Bool => "bool",
            Self::Real => "real",
            Self::String => "string",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeExpr {
    /// A scalar base type, optionally with a `uint(bits: N)`-style width.
    Scalar {
        base: ScalarBase,
        width: Option<Box<Expr>>,
        span: Span,
    },
    /// `list of <element>`, with the optional keyed-list key expression
    /// (`list (key:it) of <type>`), recorded.
    List {
        element: Box<TypeExpr>,
        key: Option<Box<Expr>>,
        span: Span,
    },
    /// A user-defined type name.
    Named { name: String, span: Span },
    /// A when-qualified type (`NO_CONSTRAINT env` — clause 6.7): the
    /// subtype variant of a base type. Instances of the field carry the
    /// subtype's synthesized view (its when members composed onto the
    /// base).
    WhenQualified {
        value: String,
        base: Box<TypeExpr>,
        span: Span,
    },
    /// An inline enumeral list type: `[imm, reg]`.
    InlineEnum { names: Vec<String>, span: Span },
    /// A template's formal parameter used in a type position
    /// (`<type>`, `<key'type>`) — the raw text between the angle
    /// brackets. Bound during template instantiation, a later milestone.
    Formal { name: String, span: Span },
    /// `<formal>(bits: exp)` — a width-qualified formal type, the shape
    /// of a 8.5.4 derived-type default (`<second'type> =
    /// <first'type>(bits: <first'exp>)`). Substitution resolves the
    /// formal: a scalar actual takes the substituted width; other
    /// actuals keep the qualified spelling over the actual's rendering.
    FormalWidth {
        name: String,
        width: Box<Expr>,
        span: Span,
    },
    /// A template's value actual in a template-argument list
    /// (`fifo of (byte, 8)`, clause 8.5.2): a constant expression, not
    /// a type. Canonical instance names render it through
    /// [`render_expr_compact`].
    Value { expr: Box<Expr>, span: Span },
    /// A template instantiation in a type position (`deque of int`,
    /// `map of (key_t, value_t)`).
    TemplateRef {
        name: String,
        args: Vec<TypeExpr>,
        span: Span,
    },
    /// `typeof(exp)` in a type position (clause 5.9): the static type of
    /// `exp` — the expression is never evaluated (purely compile-time;
    /// typical use is inside macros). Resolution against the current
    /// minimal type information happens during elaboration: a field path,
    /// a local `var`, a method parameter or a literal resolves; anything
    /// else is reported (`E0208`) and the placeholder stays.
    TypeOf { expr: Box<Expr>, span: Span },
    /// `typeof_item(exp)` in a type position (clause 5.9): the element
    /// type of a list-typed `exp`. A non-list argument is `E0209`.
    TypeOfItem { expr: Box<Expr>, span: Span },
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Scalar { span, .. }
            | TypeExpr::List { span, .. }
            | TypeExpr::Named { span, .. }
            | TypeExpr::WhenQualified { span, .. }
            | TypeExpr::InlineEnum { span, .. }
            | TypeExpr::Formal { span, .. }
            | TypeExpr::FormalWidth { span, .. }
            | TypeExpr::Value { span, .. }
            | TypeExpr::TemplateRef { span, .. }
            | TypeExpr::TypeOf { span, .. }
            | TypeExpr::TypeOfItem { span, .. } => *span,
        }
    }

    /// The declared (or template) name a type position names: the
    /// identifier of a named type or of a template instantiation — the
    /// name the well-formedness pass resolves against declarations.
    /// `None` for the shapes that are not plain names.
    pub fn declared_name(&self) -> Option<&str> {
        match self {
            TypeExpr::Named { name, .. } | TypeExpr::TemplateRef { name, .. } => Some(name),
            _ => None,
        }
    }

    /// A canonical textual form, used to name monomorphized template
    /// instances (8.3: "any two instances of a template, if their
    /// actual parameters refer to exactly the same types, are
    /// considered to be the same instance").
    pub fn render(&self) -> String {
        match self {
            TypeExpr::Scalar { base, width, .. } => match width.as_deref() {
                Some(Expr::IntLiteral { text, .. }) => {
                    format!("{}(bits: {})", base.name(), text)
                }
                _ => base.name().to_owned(),
            },
            TypeExpr::List { element, .. } => format!("list of {}", element.render()),
            TypeExpr::Named { name, .. } => name.clone(),
            TypeExpr::WhenQualified { value, base, .. } => {
                format!("{value} {}", base.render())
            }
            TypeExpr::InlineEnum { names, .. } => format!("[{}]", names.join(", ")),
            TypeExpr::Formal { name, .. } => format!("<{name}>"),
            TypeExpr::FormalWidth { name, width, .. } => {
                format!("{name}(bits: {})", render_expr_compact(width))
            }
            TypeExpr::Value { expr, .. } => render_expr_compact(expr),
            TypeExpr::TemplateRef { name, args, .. } => template_instance_name(name, args),
            TypeExpr::TypeOf { expr, .. } => format!("typeof({})", render_expr_compact(expr)),
            TypeExpr::TypeOfItem { expr, .. } => {
                format!("typeof_item({})", render_expr_compact(expr))
            }
        }
    }
}

/// A compact source-like rendering of an expression, used only for
/// diagnostics and canonical type names (there is no general expression
/// printer in this milestone). Shapes beyond these render as `...`.
pub fn render_expr_compact(expr: &Expr) -> String {
    match expr {
        Expr::IntLiteral { text, .. } | Expr::RealLiteral { text, .. } => text.clone(),
        Expr::BitLiteral { text, .. } => text.clone(),
        Expr::BoolLiteral { value, .. } => {
            if *value {
                "TRUE".to_owned()
            } else {
                "FALSE".to_owned()
            }
        }
        Expr::StringLiteral { value, .. } => format!("\"{value}\""),
        Expr::Ident { name, .. } => name.clone(),
        Expr::Formal { name, .. } => format!("<{name}>"),
        Expr::MemberAccess { object, name, .. } => {
            format!("{}.{}", render_expr_compact(object), name)
        }
        Expr::StaticAccess {
            type_name, member, ..
        } => format!("{type_name}::{member}"),
        Expr::AnnotationTypeRef { name, .. } => format!("@{name}"),
        Expr::Paren { expr, .. } => format!("({})", render_expr_compact(expr)),
        Expr::Binary { op, lhs, rhs, .. } => format!(
            "{} {} {}",
            render_expr_compact(lhs),
            binary_op_text(*op),
            render_expr_compact(rhs)
        ),
        Expr::Unary {
            op, expr: inner, ..
        } => format!("{}{}", unary_op_text(*op), render_expr_compact(inner)),
        Expr::Call { callee, args, .. } => format!(
            "{}({})",
            render_expr_compact(callee),
            args.iter()
                .map(render_expr_compact)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expr::Index { base, index, .. } => {
            format!(
                "{}[{}]",
                render_expr_compact(base),
                render_expr_compact(index)
            )
        }
        Expr::BitSlice {
            base, high, low, ..
        } => format!(
            "{}[{}:{}]",
            render_expr_compact(base),
            render_expr_compact(high),
            render_expr_compact(low)
        ),
        Expr::CastAs {
            expr: inner, ty, ..
        } => {
            format!("{}.as_a({})", render_expr_compact(inner), ty.render())
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
            ..
        } => format!(
            "{} ? {} : {}",
            render_expr_compact(cond),
            render_expr_compact(then_expr),
            render_expr_compact(else_expr)
        ),
        Expr::BitConcat { items, .. } => format!(
            "%{{{}}}",
            items
                .iter()
                .map(render_expr_compact)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expr::ListConcat { items, .. } => format!(
            "{{{}}}",
            items
                .iter()
                .map(render_expr_compact)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => "...".to_owned(),
    }
}

/// The source spelling of a binary operator, for the compact renderer.
fn binary_op_text(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::LogicalOr => "||",
        BinaryOp::LogicalAnd => "&&",
        BinaryOp::BitOr => "|",
        BinaryOp::BitXor => "^",
        BinaryOp::BitAnd => "&",
        BinaryOp::Eq => "==",
        BinaryOp::NotEq => "!=",
        BinaryOp::ListPtrEq => "list_ptr==",
        BinaryOp::ListPtrNe => "!list_ptr=",
        BinaryOp::IdentityEq => "==",
        BinaryOp::IdentityNe => "!=",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::Match => "~",
        BinaryOp::NotMatch => "!~",
        BinaryOp::ShiftLeft => "<<",
        BinaryOp::ShiftRight => ">>",
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Mod => "%",
        BinaryOp::Imply => "=>",
    }
}

/// The source spelling of a unary operator, for the compact renderer.
fn unary_op_text(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Not => "!",
        UnaryOp::Negate => "-",
        UnaryOp::Plus => "+",
        UnaryOp::BitNot => "~",
    }
}

/// The canonical name of a template instance (8.3):
/// `name of (arg, arg)` with each argument rendered canonically.
pub fn template_instance_name(name: &str, args: &[TypeExpr]) -> String {
    let rendered: Vec<String> = args.iter().map(|arg| arg.render()).collect();
    format!("{name} of ({})", rendered.join(", "))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    LogicalOr,
    LogicalAnd,
    BitOr,
    BitXor,
    BitAnd,
    Eq,
    NotEq,
    /// `lhs list_ptr== rhs` — TRUE iff both operands denote the same list
    /// object (pointer identity, clause 4.11.4); the regular [`BinaryOp::Eq`]
    /// stays item-by-item. Both operands must be lists of the same type.
    ListPtrEq,
    /// `lhs !list_ptr= rhs` — the negation of [`BinaryOp::ListPtrEq`]
    /// (clause 4.11.4).
    ListPtrNe,
    IdentityEq,
    IdentityNe,
    Lt,
    Le,
    Gt,
    Ge,
    /// `lhs ~ pattern` — native string matching (clause 4.12), case
    /// insensitive over the full string.
    Match,
    /// `lhs !~ pattern` — the negation of [`BinaryOp::Match`].
    NotMatch,
    ShiftLeft,
    ShiftRight,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    /// `=>` constraint implication (`a => b` is `!a || b`).
    Imply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Negate,
    Plus,
    BitNot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    IntLiteral {
        text: String,
        span: Span,
    },
    RealLiteral {
        text: String,
        span: Span,
    },
    /// Sized/unsized based literal such as `8'b1010` or `'hFF` (raw text).
    BitLiteral {
        text: String,
        span: Span,
    },
    BoolLiteral {
        value: bool,
        span: Span,
    },
    StringLiteral {
        value: String,
        span: Span,
    },
    Ident {
        name: String,
        span: Span,
    },
    /// A template's value parameter used in an expression position
    /// (`<depth'exp>` inside the body, clause 8.5.2) — the raw
    /// `tag'exp` text between the angle brackets. Substituted with the
    /// instance's constant actual at instantiation.
    Formal {
        name: String,
        span: Span,
    },
    MemberAccess {
        object: Box<Expr>,
        name: String,
        name_span: Span,
        span: Span,
    },
    /// `callee(args)` — the callee is a member access or bare identifier.
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    /// `base[index]` list indexing.
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },
    Paren {
        expr: Box<Expr>,
        span: Span,
    },
    /// `cond ? then_expr : else_expr`
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
        span: Span,
    },
    /// A quoted hierarchical HDL path (`'memory_tb.address'`,
    /// `'top.bus[3]'`, or an escaped HDL identifier) — read or
    /// assigned through the simulator bridge ([`crate::hdl`]).
    HdlPath {
        path: String,
        span: Span,
    },
    /// `new [<type>] [with { <assignments> }]` — instance creation
    /// (clause 6.3). The `with` block records field assignments for the
    /// fresh instance.
    New {
        ty: Option<TypeExpr>,
        inits: Vec<Stmt>,
        span: Span,
    },
    /// `select { <weight> : <choice>; .. }` — a weighted distribution
    /// expression (clause 10), typically the right side of a
    /// `keep soft <field> == select { .. }`. Weights are structural;
    /// every choice (`min`, `max`, `others`, `edges`,
    /// `normal(mean, stddev)`, or a value expression) is recorded as
    /// raw tokens — the sampler treats select constraints as no-ops
    /// until the distribution arc.
    Select {
        arms: Vec<SelectArm>,
        span: Span,
    },
    /// `expr.as_a(type)` cast.
    CastAs {
        expr: Box<Expr>,
        ty: TypeExpr,
        span: Span,
    },
    /// `set_of_values(<type>)` / `full_set_of_values(<type>)`
    /// (5.10.5/5.10.6) — the set of all legal (or possible) values of a
    /// numeric or enumeral type. The argument parses as a type, not an
    /// expression.
    SetOfValues {
        ty: TypeExpr,
        full: bool,
        span: Span,
    },
    /// Bit slice `base[high:low]` (integer extraction).
    BitSlice {
        base: Box<Expr>,
        high: Box<Expr>,
        low: Box<Expr>,
        span: Span,
    },
    /// `element in [a, b]` / `element in [low .. high]` membership.
    InSet {
        element: Box<Expr>,
        set: InSetExpr,
        span: Span,
    },
    /// `{ e1; e2; ... }` — the list-concat operator of the precedence
    /// table (clause 4.6, Table 12): a fresh list; each element
    /// contributes itself, and a list element contributes its items. The
    /// element type is not known at the literal (a variable's declared
    /// type names it at run time).
    ListConcat {
        items: Vec<Expr>,
        span: Span,
    },
    /// `%{ e1, e2, ... }` — the bit-concatenation operator (clause 4.6,
    /// Table 12). The first operand is the most significant; see the
    /// LANG-29 rules in [`crate::numeral`].
    BitConcat {
        items: Vec<Expr>,
        span: Span,
    },
    /// `expr is a ty` / `expr is not a ty` — the type check operator
    /// (clause 4.17.1), with the optional `(name)` binding of a true match
    /// to a local. Runtime type dispatch is exact-name only; there is
    /// no inheritance-aware type system yet.
    IsA {
        expr: Box<Expr>,
        ty: TypeExpr,
        binding: Option<String>,
        negated: bool,
        span: Span,
    },
    /// `(exp1, ..., expN) [not] in_table { row; row; ... }` (clause
    /// 4.11.8). TRUE iff some row matches the tuple element-wise — a
    /// scalar row element by `==`, a set row element by `in`; `not`
    /// negates. A tuple is an expression only in this construct, so the
    /// parser produces [`Expr::InTable`] atomically (never an
    /// intermediate tuple expression).
    InTable {
        tuple: Vec<Expr>,
        rows: Vec<Vec<TableElem>>,
        negated: bool,
        span: Span,
    },
    /// `evaluate [type] [(var)] { action; ... }` (clause 4.17.7) — an
    /// expression: the actions run, and the value of the named variable
    /// (`value` by default) after the block is the value. The variable
    /// is visible only inside the block and starts at its type's
    /// default. `type` given → that type; otherwise the type is
    /// inferred at run time from the context (the declared type of the
    /// assignment/`var` target or of the call's parameter); when
    /// neither exists the interpreter reports `E0122`. `return`/`wait`/
    /// `sync` inside are rejected at parse time (`E0123`).
    Evaluate {
        ty: Option<TypeExpr>,
        var: Option<String>,
        body: Vec<Stmt>,
        span: Span,
    },
    /// `struct-exp.qual'qual'...'field` — a field access qualified by
    /// when-subtype words (clause 4.17.3). The qualifier sequence is
    /// legal iff the same words separated by spaces would form a legal
    /// when-subtype name; qualifiers already implied by the static type
    /// of the base expression may be omitted. Each qualifier is a value
    /// word (`red`) or a full `value'id` pair (`red'color`) — both
    /// spellings lex identically after the dot here, so every qualifier
    /// is recorded value-only and resolution matches a word against the
    /// synthesized when view's (field id, value) pairs, by value or (for
    /// a Boolean determinant's short form) by field id.
    QualifiedField {
        base: Box<Expr>,
        qualifiers: Vec<WhenQualifier>,
        field: String,
        field_span: Span,
        span: Span,
    },
    /// A set literal `[a, b, c]` / `[lo..hi]` / `[]` (clause 5.2.12) in
    /// expression position — the same shape the `in` operator and
    /// `in_table` rows take, now also usable as a value (`for each in
    /// [red..blue]`, 20.2.5). Enumeral bounds iterate as the enumerands
    /// in the `for each` path; as a general value the set carries the
    /// items' indices (the value model keeps intervals only).
    SetLiteral {
        items: InSetExpr,
        span: Span,
    },
    /// `Type::member` — the static access (clause 4.17.4). One shared
    /// occurrence per type: a static field's value, a static method
    /// (when the access is a call's callee) or a static event (as an
    /// `emit`/`on` target). The member must be declared `static` in
    /// exactly `Type` — not a `like` parent — for the access to be
    /// legal (E0307). A path may start here and continue through
    /// non-static fields (`Type::field.sub`).
    StaticAccess {
        type_name: String,
        member: String,
        member_span: Span,
        span: Span,
    },
    /// `@name` in expression position — the annotation TYPE named
    /// (clause 35.4): the receiver of the annotation API's static
    /// methods (`@development.get_all_annotations()`). A bare `@name`
    /// has no value; the postfix chain reads the member access.
    AnnotationTypeRef {
        name: String,
        span: Span,
    },
    /// `target chosen_from read_only(list)` — the `keep` constraint form
    /// of clause 10.5.8: the target (a simple generative struct/unit
    /// path) is assigned a pointer to one of the elements of the read-only
    /// list, chosen so the other constraints on paths through the target
    /// hold. The mandatory `read_only(...)` wrapper is checked and
    /// unwrapped at parse time (`E0131` otherwise); `list` records the
    /// wrapped expression as written. The node is not an evaluatable
    /// expression: it is applied by the `gen` chosen_from protocol
    /// ([`crate::interp`]) when its target is generated, and evaluating
    /// it anywhere else reports `E0402`.
    ChosenFrom {
        target: Box<Expr>,
        list: Box<Expr>,
        span: Span,
    },
}

/// The right-hand side of an `in` membership expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InSetExpr {
    /// `[a, b, c]` — any match.
    Items(Vec<Expr>),
    /// `[low .. high]` — inclusive numeric range.
    Range(Box<Expr>, Box<Expr>),
    /// `[a, lo .. hi, b]` — a bracket literal mixing single values and
    /// inclusive ranges (clause 5.2.12's range list): matches when any
    /// part matches. The parser builds it only when the literal mixes
    /// the two forms, so each part is an [`InSetExpr::Items`] (a run of
    /// consecutive single values) or an [`InSetExpr::Range`], never
    /// another `Union` or an `Expr`. Pure value lists stay `Items` and a
    /// lone range stays `Range`.
    Union(Vec<InSetExpr>),
    /// Any other set expression (clause 4.11.6's set-exp): a value that
    /// evaluates to a set (or a list — membership by item equality).
    /// The bracket-literal forms above keep their dedicated evaluation.
    Expr(Box<Expr>),
}

impl InSetExpr {
    /// The expressions written in the set, in source order: the items,
    /// the range bounds (low then high), the general set expression, or
    /// a union's parts in turn.
    pub fn sub_exprs(&self) -> Vec<&Expr> {
        match self {
            InSetExpr::Items(items) => items.iter().collect(),
            InSetExpr::Range(low, high) => vec![low, high],
            InSetExpr::Union(parts) => parts.iter().flat_map(InSetExpr::sub_exprs).collect(),
            InSetExpr::Expr(expr) => vec![expr],
        }
    }

    /// [`Self::sub_exprs`], mutably.
    pub fn sub_exprs_mut(&mut self) -> Vec<&mut Expr> {
        match self {
            InSetExpr::Items(items) => items.iter_mut().collect(),
            InSetExpr::Range(low, high) => vec![low, high],
            InSetExpr::Union(parts) => parts
                .iter_mut()
                .flat_map(InSetExpr::sub_exprs_mut)
                .collect(),
            InSetExpr::Expr(expr) => vec![expr],
        }
    }
}

/// One element of an `in_table` row (clause 4.11.8): a scalar expression
/// (matched against the tuple element by `==`) or a set (matched by
/// `in` — a set literal for enum/bool elements, any set expression for
/// numeric elements).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableElem {
    /// A scalar row element.
    Scalar(Expr),
    /// A set literal `[a, b]` / `[lo..hi]`.
    Set(InSetExpr),
    /// `set_of_values(T)` / `full_set_of_values(T)` (5.10.5/5.10.6).
    TypeSet { ty: TypeExpr, full: bool },
}

/// One weighted arm of a [`Expr::Select`] distribution: the weight
/// expression and the choice's raw tokens (clause 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectArm {
    pub weight: Expr,
    pub choice: Vec<crate::lexer::Token>,
}

/// A temporal expression (clause 12): the grammar behind `expect`/
/// `assume` members. Sampling propagation (12.1.4) and path evaluation
/// (12.3) run in the temporal core; the interpreter binds instance event
/// identities and supplies recorded expression histories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemporalExpr {
    /// `@event` — the unary event operator (12.2.5); dotted path, the
    /// last segment may carry the HDL `$` suffix. A static event uses
    /// one type-qualified `Type::event` segment.
    EventRef { path: Vec<String> },
    /// A receiver path with a list index, bound to an event when activated.
    IndexedEventRef { target: Expr },
    /// `cycle` (12.2.3).
    Cycle,
    /// `true(exp)` — a proposition (12.2.4).
    True { expr: Expr },
    /// `change(exp)` / `rise(exp)` / `fall(exp)` edge samples (12.2.18).
    EdgeSample { routine: EdgeRoutine, expr: Expr },
    /// `{ a; b; .. }` sequence (12.2.9).
    Sequence { items: Vec<TemporalExpr> },
    /// `lhs => rhs` yield (12.2.14) — the expect-operator shape.
    Yield {
        lhs: Box<TemporalExpr>,
        rhs: Box<TemporalExpr>,
    },
    /// `a and b` (12.2.7).
    And(Box<TemporalExpr>, Box<TemporalExpr>),
    /// `a or b` (12.2.8).
    Or(Box<TemporalExpr>, Box<TemporalExpr>),
    /// `not te` (12.2.17).
    Not(Box<TemporalExpr>),
    /// `fail te` (12.2.13).
    Fail(Box<TemporalExpr>),
    /// `eventually te` (12.2.15).
    Eventually(Box<TemporalExpr>),
    /// `[n]*te`, `~[l..h]*te`, `[l..h]*te` — fixed, true-match and
    /// first-match repeats (12.2.10–12.2.12).
    Repeat {
        kind: RepeatKind,
        low: Option<Expr>,
        high: Option<Expr>,
        te: Box<TemporalExpr>,
    },
    /// `te @event` — the binary sampling operator (12.2.6); the sampling
    /// event applies to all sub-expressions.
    Sampled {
        te: Box<TemporalExpr>,
        event: Box<TemporalExpr>,
    },
    /// `( te )` — grouping.
    Group(Box<TemporalExpr>),
    /// `detach(te)` — the operand is evaluated as an independent attempt
    /// stream that starts with the enclosing expression's attempt, not at
    /// the position where the enclosing sequence reaches it. The operand
    /// inherits the context sampling like any other sub-expression.
    Detach(Box<TemporalExpr>),
    /// `te exec { actions }` — the actions run at each sampling point
    /// where `te` succeeds.
    Exec {
        te: Box<TemporalExpr>,
        body: Vec<Stmt>,
    },
}

impl TemporalExpr {
    /// The direct sub-expressions.
    pub fn children(&self) -> Vec<&TemporalExpr> {
        match self {
            Self::EventRef { .. }
            | Self::IndexedEventRef { .. }
            | Self::Cycle
            | Self::True { .. }
            | Self::EdgeSample { .. } => Vec::new(),
            Self::Sequence { items } => items.iter().collect(),
            Self::Yield { lhs, rhs } | Self::And(lhs, rhs) | Self::Or(lhs, rhs) => {
                vec![lhs, rhs]
            }
            Self::Sampled { te, event } => vec![te, event],
            Self::Not(te)
            | Self::Fail(te)
            | Self::Eventually(te)
            | Self::Group(te)
            | Self::Detach(te)
            | Self::Repeat { te, .. }
            | Self::Exec { te, .. } => vec![te],
        }
    }

    /// Every `exec` action block, at any depth.
    pub fn exec_bodies(&self) -> Vec<&[Stmt]> {
        let mut bodies: Vec<&[Stmt]> = self
            .children()
            .into_iter()
            .flat_map(TemporalExpr::exec_bodies)
            .collect();
        if let Self::Exec { body, .. } = self {
            bodies.push(body);
        }
        bodies
    }

    /// [`TemporalExpr::exec_bodies`] for rewriting passes.
    pub fn exec_bodies_mut(&mut self) -> Vec<&mut Vec<Stmt>> {
        match self {
            Self::EventRef { .. }
            | Self::IndexedEventRef { .. }
            | Self::Cycle
            | Self::True { .. }
            | Self::EdgeSample { .. } => Vec::new(),
            Self::Sequence { items } => items
                .iter_mut()
                .flat_map(TemporalExpr::exec_bodies_mut)
                .collect(),
            Self::Yield { lhs, rhs } | Self::And(lhs, rhs) | Self::Or(lhs, rhs) => {
                let mut bodies = lhs.exec_bodies_mut();
                bodies.extend(rhs.exec_bodies_mut());
                bodies
            }
            Self::Sampled { te, event } => {
                let mut bodies = te.exec_bodies_mut();
                bodies.extend(event.exec_bodies_mut());
                bodies
            }
            Self::Not(te)
            | Self::Fail(te)
            | Self::Eventually(te)
            | Self::Group(te)
            | Self::Detach(te)
            | Self::Repeat { te, .. } => te.exec_bodies_mut(),
            Self::Exec { te, body } => {
                let mut bodies = te.exec_bodies_mut();
                bodies.push(body);
                bodies
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeRoutine {
    Change,
    Rise,
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind {
    /// `delay(exp)`: that many units of simulation time, held as a repeat
    /// of the global `cycle` that no sampling event applies to.
    Delay,
    /// `[n]` / `[n..n]` fixed repeat.
    Fixed,
    /// `~[l..h]` true-match repeat.
    TrueMatch,
    /// `[l..h]` first-match repeat (sequence items only).
    FirstMatch,
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::IntLiteral { span, .. }
            | Expr::RealLiteral { span, .. }
            | Expr::BitLiteral { span, .. }
            | Expr::BoolLiteral { span, .. }
            | Expr::StringLiteral { span, .. }
            | Expr::Ident { span, .. }
            | Expr::Formal { span, .. }
            | Expr::MemberAccess { span, .. }
            | Expr::Call { span, .. }
            | Expr::Index { span, .. }
            | Expr::Binary { span, .. }
            | Expr::Unary { span, .. }
            | Expr::Paren { span, .. }
            | Expr::Ternary { span, .. }
            | Expr::CastAs { span, .. }
            | Expr::SetOfValues { span, .. }
            | Expr::BitSlice { span, .. }
            | Expr::InSet { span, .. }
            | Expr::ListConcat { span, .. }
            | Expr::BitConcat { span, .. }
            | Expr::IsA { span, .. }
            | Expr::InTable { span, .. }
            | Expr::Evaluate { span, .. }
            | Expr::QualifiedField { span, .. }
            | Expr::SetLiteral { span, .. }
            | Expr::StaticAccess { span, .. }
            | Expr::AnnotationTypeRef { span, .. }
            | Expr::New { span, .. }
            | Expr::Select { span, .. }
            | Expr::ChosenFrom { span, .. }
            | Expr::HdlPath { span, .. } => *span,
        }
    }
}
