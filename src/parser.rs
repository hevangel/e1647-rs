//! Recursive-descent parser for the declared subset of the e language.
//!
//! Supported: `struct` / `unit` / `extend` / `type` declarations with
//! optional `like` inheritance, field declarations (single names and `a, b:`
//! name groups) with the clause 6.9.1 prefix set (`package`/`protected`/
//! `private` visibility, `const`, `!`, `~`, `%` and the contextual `static`
//! prefix — clause 6.9.3 fields, 17.2.2 methods, 11.1.4.1 events, 11.2 `on`
//! blocks), scalar (`uint(bits: 8)`-style widths included), `list of`, and
//! named types, field init values (`= init-value`, clause 6.9.1/6.9.2),
//! enumeral type declarations, `keep` and `keep soft` constraint
//! expressions — including the clause 10.5.8 `target chosen_from
//! read_only(list)` form, whose right side must be exactly a
//! `read_only(exp)` call (`E0131` otherwise) — `when` subtype members
//! (`value'id` modifiers per the
//! reference grammar's `struct_type_modifier`), and method members with
//! parameter lists and statement bodies (local `var` declarations,
//! assignments, expression statements including calls and indexing,
//! `return`, braced `if`/`else`, `while` with `break`/`continue`, `print`
//! and `gen`). The 2019 additions: `interface` declarations (clause 6.13)
//! whose members are body-less method signatures, and the `implementing
//! I1, I2, ...` clause on structs, units and extends (clause 6.3) — both
//! recorded on the AST; the interface well-formedness rules are checked
//! in [`crate::check`]. The static access `Type::member` (clause 4.17.4)
//! parses in expression position and in `on`/`emit` targets. Brace
//! grouping is pure syntax (clause 4.3.2 module level, 4.3.3 member
//! lists): a bare `{ ... }` splices its contents into the enclosing
//! list, and groups nest. A statement (or member) may also span code
//! segments (clause 4.2.3): the lexer skips prose between `'> and `<'`,
//! so the parser sees one continuous token stream.
//!
//! Quoted hierarchical HDL paths are primary expressions: simple dotted
//! names, `[...]` indexes and backslash-escaped HDL identifiers preserve
//! their exact text and source span for the simulator bridge.
//!
//! The 2019 annotations (clause 35) parse here: the `[package]
//! [repeatable] annotation @name { member; ... }` declaration (35.2)
//! and the `@name` / `@name(attr = const-exp, ...)` attachments
//! immediately before a type declaration/extension, a template
//! declaration/extension, a struct/interface member or a macro
//! definition (35.3) — recorded on the AST nodes, no effect on
//! semantics. An attachment before a `when` block is `E0140`; the
//! body/member restrictions are the well-formedness pass's (E0137,
//! E0138, E0139) and the same-module rule (E0321) runs per file from
//! [`parse_unchecked`]. In expression position `@name` is the
//! annotation type (35.4's API receiver).
//!
//! Everything else (events, temporal expressions, coverage, the
//! single-statement `if ... do` form, `for`/`repeat` loops) is a later
//! roadmap stage: the parser reports an explicit diagnostic and recovers at
//! declaration, member or statement boundaries. Under errors the AST is
//! partial — constructs that failed to parse are omitted, and the recorded
//! diagnostics are authoritative.
//!
//! ## Diagnostic codes
//!
//! - `E0001` lexical error (converted from [`crate::lexer::LexError`])
//! - `E0101` expected a top-level declaration (`struct`/`unit`/`extend`/`type`)
//! - `E0102` expected an identifier
//! - `E0103` expected `:`
//! - `E0104` expected a type
//! - `E0105` expected `;`
//! - `E0106` expected an opening delimiter (`{` or `[`)
//! - `E0107` expected a closing delimiter (`}` or `]`)
//! - `E0108` expected an expression
//! - `E0109` expected `(` in a method parameter list
//! - `E0110` expected `)`
//! - `E0111` expected `bits` in a width specification
//! - `E0112` expected `of` after `list`
//! - `E0113` unsupported member or statement kind
//! - `E0114` reserved (formerly "unsupported construct"; every construct it
//!   covered is now either supported or has its own code)
//! - `E0115` expected `is` in a method declaration
//! - `E0116` user-written `extend global` (clause 4.4.2.2)
//! - `E0117` unsupported or misplaced preprocessor directive (clause 21)
//! - `E0118` expected the match expression string of a macro definition
//!   (clause 15)
//! - `E0119` reserved (the temporal expression of an `expect`/`assume`
//!   member now reports `E0120` when missing)
//! - `E0120` unsupported, unexpected or missing temporal-expression
//!   construct (clause 12)
//! - `E0121` `in_table` row/tuple arity mismatch (clause 4.11.8)
//! - `E0122` `evaluate` result type cannot be inferred (clause 4.17.7) —
//!   documented here per the migration's code allocation; raised by the
//!   interpreter, where the inference contexts (the declared type of the
//!   assignment/`var` target or of the call's parameter) actually resolve
//! - `E0123` `return`/`wait`/`sync` inside an `evaluate` block (clause 4.17.7)
//! - `E0126` a template value parameter without a scalar type (clause 8.5.2)
//! - `E0128` a `template extend` whose parameter list has no entries
//!   (clause 8.6)
//! - `E0129` a defaulted template parameter followed by a non-defaulted
//!   one (clause 8.5.4)
//! - `E0131` `chosen_from` right side is not `read_only(exp)` (clause 10.5.8)
//! - `E0744` a TLM port or socket declaration (excluded, STD-01)
//! - `E0201` duplicate declaration name
//! - `E0202` duplicate field name
//! - `E0203` unknown type name
//! - `E0204` unknown identifier referenced in a `keep` constraint
//! - `E0205` width must be positive
//! - `E0206` duplicate name in an inner scope (parameter, local variable or
//!   enumeral)

use crate::ast::{
    BinaryOp, Declaration, DeclarationKind, Enumeral, Expr, Field, InSetExpr, KeepConstraint,
    Member, MethodDecl, MethodModifier, OnDecl, Param, ScalarBase, Span, Stmt, SubtypeModifier,
    TableElem, TypeExpr, UnaryOp, WhenDecl, WhenQualifier,
};
use crate::diagnostic::Diagnostic;
use crate::lexer::{self, Position, Token, TokenKind};
use crate::macros;
use crate::preproc;
use crate::tables;
use std::collections::BTreeSet;

/// Predefined e names that lex as keywords but appear as bare values or
/// call targets in real code (`set_config(print, radix, hex)`,
/// `pack(NULL, it)`, `it.x`, `wait until rise(sig)`). In expression and
/// statement position they are treated as plain identifiers.
const PREDEFINED_NAMES: &[&str] = &[
    "print",
    "radix",
    "hex",
    "dec",
    "bin",
    "items",
    "simulation",
    "NULL",
    "index",
    "it",
    "rise",
    "fall",
    "change",
    "TEST_DONE",
    // Method/field/var names of Table 8 keywords in real code (`me.x`,
    // `add(item: <type>)`, `key_exists(key)`, `result = new …` in the
    // etl corpus).
    "me",
    "item",
    "key",
    // Message-verbosity levels (`message(LOW, …)`).
    "LOW",
    "MEDIUM",
    "HIGH",
    // The predefined any_unit instance-path query (7.4): `e_path()`.
    "e_path",
];

fn is_predefined_name(word: &str) -> bool {
    PREDEFINED_NAMES.contains(&word)
}

/// Binary operator rows of IEEE 1647-2019 Table 12 (clause 4.6), loosest
/// first to match the parse order. The full table, tightest binding
/// first: `[]`/`[..]`/`[:]` indexing, slicing and bit slicing · `f()`
/// calls · `::` static access (clause 4.17.4; a prefix-level construct
/// parsed in [`Parser::parse_primary`], not a binary row) · `.` dot · unary `~ ! not` ·
/// `{...;...}` list concatenation · `%{...}` bit concatenation · unary
/// `+ -` · `* / %` · binary `+ -` · `>> <<` · `< <= > >=` ·
/// `is [not] a` · `== != list_ptr== !list_ptr=` · `=== !==` · `~ !~`
/// string match · `in not in` (and `in_table`, a later task) · `&` ·
/// `|` · `^` · `&& and` · `|| or` · `=>` · `? :`.
///
/// The rows here carry the expression-binary operators of that order.
/// Arithmetic, shifts, relations and the logical rows follow C; `&`
/// binds tighter than `|`, which binds tighter than `^`; `==` / `!=`
/// bind tighter than `===` / `!==`. The word spellings (`and`, `or`,
/// `xor`) share the level of their symbol twins. All rows are
/// left-associative. Four table entries are not rows here: `in` and
/// `~` / `!~` sit between these rows (see [`IN_LEVEL`],
/// [`MATCH_LEVEL`]), `is [not] a` takes a type operand instead of an
/// expression (see [`ISA_LEVEL`]), and `? :` — the loosest construct —
/// is parsed in [`Parser::parse_expr`]. The `{...;...}` list concat of
/// Table 12 is an operand shape, not a binary row: it parses in primary
/// position.
const BINARY_LEVELS: &[&[(&str, BinaryOp)]] = &[
    &[("=>", BinaryOp::Imply)],
    &[("||", BinaryOp::LogicalOr), ("or", BinaryOp::LogicalOr)],
    &[("&&", BinaryOp::LogicalAnd), ("and", BinaryOp::LogicalAnd)],
    &[("^", BinaryOp::BitXor), ("xor", BinaryOp::BitXor)],
    &[("|", BinaryOp::BitOr)],
    &[("&", BinaryOp::BitAnd)],
    &[("===", BinaryOp::IdentityEq), ("!==", BinaryOp::IdentityNe)],
    &[
        ("==", BinaryOp::Eq),
        ("!=", BinaryOp::NotEq),
        ("list_ptr==", BinaryOp::ListPtrEq),
        ("!list_ptr=", BinaryOp::ListPtrNe),
    ],
    &[
        ("<", BinaryOp::Lt),
        ("<=", BinaryOp::Le),
        (">", BinaryOp::Gt),
        (">=", BinaryOp::Ge),
    ],
    &[("<<", BinaryOp::ShiftLeft), (">>", BinaryOp::ShiftRight)],
    &[("+", BinaryOp::Add), ("-", BinaryOp::Sub)],
    &[
        ("*", BinaryOp::Mul),
        ("/", BinaryOp::Div),
        ("%", BinaryOp::Mod),
    ],
];

/// `in` membership (Table 12's `in not in` row, which will also carry
/// `in_table`) is not a [`BINARY_LEVELS`] row: its right operand is a
/// set. It binds tighter than the `&` row and looser than the `~ !~`
/// string-match row (clause 4.6).
const IN_LEVEL: usize = 6;

/// `~` / `!~` string match (Table 12's match row) is not a
/// [`BINARY_LEVELS`] row: neither operand is restricted to a string. It
/// binds tighter than the `in` row and looser than the `=== !==` row
/// (clause 4.6, Table 12).
const MATCH_LEVEL: usize = 7;

/// `is [not] a <type>` (Table 12's `is a / is not a` row) is not a
/// [`BINARY_LEVELS`] row: its right operand is a type, not an
/// expression. It binds tighter than the `== !=` row and looser than the
/// relational row (clause 4.6, Table 12).
const ISA_LEVEL: usize = 10;

/// The [`BINARY_LEVELS`] row for a parse level, if the level is a plain
/// binary-operator row. Three special levels sit between rows: `in`
/// ([`IN_LEVEL`]) and string match ([`MATCH_LEVEL`]) between the `===`
/// row and the `&` row, and `is [not] a` ([`ISA_LEVEL`]) between the
/// equality row and the relational row, so levels above a special level
/// shift by the number of specials passed.
fn binary_row_for(level: usize) -> Option<&'static [(&'static str, BinaryOp)]> {
    match level {
        0..=5 => BINARY_LEVELS.get(level).copied(),
        8..=9 => BINARY_LEVELS.get(level - 2).copied(),
        11..=14 => BINARY_LEVELS.get(level - 3).copied(),
        _ => None,
    }
}

/// Outcome of parsing one source file: whatever declarations parsed, plus
/// every diagnostic found (syntax and well-formedness).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseResult {
    pub declarations: Vec<Declaration>,
    pub diagnostics: Vec<Diagnostic>,
    /// The binding model the well-formedness pass read, built from
    /// `declarations`; `None` when that pass has not run.
    pub names: Option<crate::resolve::ResolveModel>,
}

impl ParseResult {
    /// Elaborate the parsed declarations over the model the checker read.
    pub fn elaborate(&self) -> crate::elab::Elaborated {
        match &self.names {
            Some(names) => crate::elab::elaborate_with(&self.declarations, names.clone()),
            None => crate::elab::elaborate(&self.declarations),
        }
    }
}

/// Parse e source text. Never panics on bad input; problems are reported as
/// diagnostics.
pub fn parse(source: &str) -> ParseResult {
    let mut result = parse_unchecked(source);
    let names = crate::resolve::ResolveModel::from_declarations(&result.declarations);
    result
        .diagnostics
        .extend(crate::check::check_declarations_with(
            &result.declarations,
            &names,
        ));
    result.names = Some(names);
    result
}

/// Parse without the cross-declaration well-formedness pass — for
/// multi-file drivers that merge declarations first and check the merged
/// set once. The per-file annotation-module-scope check (E0321, clause
/// 35.2) still runs here: it is defined per module, and in this
/// implementation every file is one module (an imported file is spliced
/// as whole declarations before the importing file's own), so the check
/// must see each file alone.
/// State shared by a multi-file parse in include order: the replacement
/// rules used by the pre-pass and the flag set consulted by conditional
/// directives.
#[derive(Debug, Default)]
pub struct ParseState {
    defined: BTreeSet<String>,
    preproc: crate::preproc::State,
    /// Added to every token's byte offset (see [`Position::file_tag`]).
    pub(crate) file_base: usize,
}

pub fn parse_unchecked(source: &str) -> ParseResult {
    parse_unchecked_with_state(source, &mut ParseState::default())
}

/// Parse one file while sharing preprocessor and conditional-directive
/// state with earlier files in an import chain.
pub fn parse_unchecked_with_state(source: &str, state: &mut ParseState) -> ParseResult {
    let mut diagnostics = Vec::new();
    let tokens = match lexer::tokenize(source) {
        // The pre-passes run in phase order (see `parse`).
        Ok(mut tokens) => {
            for token in &mut tokens {
                token.start.byte += state.file_base;
                token.end.byte += state.file_base;
            }
            let mut table_diagnostics = Vec::new();
            let tokens = tables::expand_tables(
                preproc::substitute_defines_with_state(tokens, &mut state.preproc),
                &mut table_diagnostics,
            );
            diagnostics.extend(table_diagnostics);
            let (tokens, macro_diagnostics) = macros::expand_macros_with_diagnostics(tokens);
            diagnostics.extend(
                macro_diagnostics
                    .into_iter()
                    .map(|d| Diagnostic::new(d.code, d.message, d.start, d.end)),
            );
            tokens
        }
        Err(err) => {
            let end = Position {
                byte: state.file_base + err.position.byte + 1,
                line: err.position.line,
                column: err.position.column + 1,
            };
            let start = Position {
                byte: state.file_base + err.position.byte,
                ..err.position
            };
            diagnostics.push(Diagnostic::new("E0001", err.message, start, end));
            return ParseResult {
                names: None,
                declarations: Vec::new(),
                diagnostics,
            };
        }
    };
    let eof = tokens.last().map(|t| t.end).unwrap_or(Position {
        byte: source.len(),
        line: 1,
        column: 1,
    });
    let mut parser = Parser::new(tokens, eof);
    parser.defined = std::mem::take(&mut state.defined);
    let declarations = parser.parse_program();
    state.defined = std::mem::take(&mut parser.defined);
    diagnostics.extend(parser.diagnostics);
    ParseResult {
        names: None,
        declarations,
        diagnostics,
    }
}

/// Whether a number token denotes a real: a fraction, or an exponent whose
/// digits-before part is plain decimal (so `0xE5` stays an integer).
fn looks_like_real(text: &str) -> bool {
    if text.contains('.') {
        return true;
    }
    match text.find(['e', 'E']) {
        Some(pos) => !text[..pos].is_empty() && text[..pos].chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    eof: Position,
    diagnostics: Vec<Diagnostic>,
    /// Names currently defined by `#define` preprocessor directives,
    /// consulted by `#ifdef` / `#ifndef` (clause 21). Directive state
    /// follows source order. The replacement-rule half of `#define`
    /// (21.3) lives in the [`crate::preproc`] token pre-pass; this set
    /// is the flag half. Both update on the same directives in the
    /// same source order.
    defined: BTreeSet<String>,
    /// `package` / `private` visibility prefix of the member being
    /// parsed (clause 22), recorded on the field, not enforced.
    member_visibility: Option<String>,
    /// Whether the member being parsed carries the contextual `static`
    /// prefix (clause 6.9.3 fields, 17.2.2 methods, 11.1.4.1 events,
    /// 11.2 `on` blocks). Set by the `static` dispatch arm of
    /// [`Parser::parse_member`], read by the member parsers, cleared
    /// after the member completes — the same flow as
    /// `member_visibility`.
    member_static: bool,
    /// Nesting depth of bare `{ ... }` statement groups at module level
    /// (clause 4.3.2). A group is pure syntax — its contents splice into
    /// the enclosing top-level list — so the group's braces are consumed
    /// transparently in `parse_program` and only tracked here to find the
    /// matching `}` of nested groups. A `}` at depth 0 is still the
    /// stray-brace diagnostic it was before the migration.
    module_group_depth: usize,
    /// Set while an interface body's members parse (clause 6.13): a
    /// method member is a SIGNATURE — `name(params)[: ret-type];` with no
    /// `is` body — and parses into a body-less [`MethodDecl`]. The flag
    /// scopes to the interface body only; elsewhere a body-less method
    /// stays the `E0115` error it always was.
    interface_body: bool,
}

/// The included body of one preprocessor directive: members in member
/// position, statements in action position, or nothing (`#define`,
/// `#undef`, and a conditional whose primary group was excluded with
/// no `#else` following).
enum HashBody {
    Members(Vec<Member>),
    Statements(Vec<Stmt>),
    Skipped,
}

impl Parser {
    fn new(tokens: Vec<Token>, eof: Position) -> Self {
        Self {
            tokens,
            pos: 0,
            eof,
            diagnostics: Vec::new(),
            defined: BTreeSet::new(),
            member_visibility: None,
            member_static: false,
            module_group_depth: 0,
            interface_body: false,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|t| &t.kind)
    }

    fn peek_second_kind(&self) -> Option<&TokenKind> {
        self.tokens.get(self.pos + 1).map(|t| &t.kind)
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn last_end(&self) -> Position {
        self.tokens
            .get(self.pos.saturating_sub(1))
            .map(|t| t.end)
            .unwrap_or(self.eof)
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        matches!(self.peek_kind(), Some(TokenKind::Keyword(k)) if k == keyword)
    }

    fn at_identifier(&self) -> bool {
        matches!(self.peek_kind(), Some(TokenKind::Identifier(_)))
    }

    fn at_punct(&self, symbol: &str) -> bool {
        matches!(self.peek_kind(), Some(TokenKind::Punctuation(p)) if p == symbol)
    }

    fn eat_keyword(&mut self, keyword: &str) -> bool {
        if self.at_keyword(keyword) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn eat_punct(&mut self, symbol: &str) -> bool {
        if self.at_punct(symbol) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn current_span(&self) -> (Position, Position) {
        match self.peek() {
            Some(token) => (token.start, token.end),
            None => (self.eof, self.eof),
        }
    }

    fn error_here(&mut self, code: &'static str, message: &str) {
        let (start, end) = self.current_span();
        self.diagnostics
            .push(Diagnostic::new(code, message, start, end));
    }

    /// Skip tokens until just past a member terminator (`;`) or until a
    /// member/declaration boundary (`}`, or a top-level declaration
    /// keyword) is reached.
    fn recover_to_member_boundary(&mut self) {
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == ";" => {
                    self.bump();
                    return;
                }
                TokenKind::Punctuation(p) if p == "}" => return,
                TokenKind::Keyword(k) if matches!(k.as_str(), "struct" | "unit" | "extend") => {
                    return;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Skip tokens until the next top-level declaration keyword.
    fn recover_to_declaration_boundary(&mut self) {
        // Recovery abandons the current top-level construct, so any
        // module-level `{ ... }` group open at the error point is
        // abandoned with it (clause 4.3.2 groups carry no state).
        self.module_group_depth = 0;
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Keyword(k) if matches!(k.as_str(), "struct" | "unit" | "extend") => {
                    return;
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Consume `symbol` or record `code`; `None` means the symbol was
    /// missing (the diagnostic is already recorded).
    fn expect_punct(&mut self, symbol: &str, code: &'static str, message: &str) -> Option<()> {
        if self.eat_punct(symbol) {
            Some(())
        } else {
            self.error_here(code, message);
            None
        }
    }

    /// Consume the identifier the caller has already checked with
    /// [`Self::at_identifier`].
    fn take_identifier(&mut self) -> (String, (Position, Position)) {
        let token = self.bump();
        let TokenKind::Identifier(name) = token.kind else {
            unreachable!("caller checked at_identifier");
        };
        (name, (token.start, token.end))
    }

    fn expect_identifier(
        &mut self,
        code: &'static str,
        message: &str,
    ) -> Option<(String, (Position, Position))> {
        if self.at_identifier() {
            Some(self.take_identifier())
        } else {
            self.error_here(code, message);
            None
        }
    }

    /// A word in identifier position that may also be a keyword spelling
    /// — template formals are conventionally named `<type>`, and `type`
    /// is a keyword (clause 8.2).
    fn expect_word(
        &mut self,
        code: &'static str,
        message: &str,
    ) -> Option<(String, (Position, Position))> {
        let (start, end) = self.current_span();
        match self.peek_kind() {
            Some(TokenKind::Identifier(_)) => Some(self.take_identifier()),
            Some(TokenKind::Keyword(word)) => {
                let word = word.clone();
                self.bump();
                Some((word, (start, end)))
            }
            _ => {
                self.error_here(code, message);
                None
            }
        }
    }

    /// A type name: an identifier, or the `global` keyword (`extend
    /// global` extends the root environment, as in Specman).
    fn expect_type_name(&mut self, message: &str) -> Option<(String, (Position, Position))> {
        if self.at_identifier() {
            return Some(self.take_identifier());
        }
        if self.peek_word_is("global") {
            let (start, end) = self.current_span();
            self.bump();
            return Some(("global".to_owned(), (start, end)));
        }
        self.error_here("E0102", message);
        None
    }

    fn parse_program(&mut self) -> Vec<Declaration> {
        let mut declarations: Vec<Declaration> = Vec::new();
        // `package` prefix of the next declaration (clause 22 visibility,
        // recorded not enforced).
        let mut packaged = false;
        // `@name(...)` attachments collected for the declaration that
        // follows (clause 35.3). Cleared when the attachable entity
        // consumes them, when the entity is rejected, or at recovery.
        let mut pending_annotations: Vec<crate::ast::Annotation> = Vec::new();
        while self.peek().is_some() {
            // Clause 35.3: `@name` attachments accumulate until the
            // entity they annotate; several may precede one entity.
            if pending_annotations.is_empty() && self.at_punct("@") {
                match self.parse_attached_annotations() {
                    Some(annotations) => {
                        if self.peek_attachable_module_entity() {
                            pending_annotations = annotations;
                        } else {
                            self.error_here(
                                "E0101",
                                "an annotation attachment must precede a struct, unit, extend, type, interface, template or macro-definition declaration (clause 35.3)",
                            );
                            self.recover_to_declaration_boundary();
                        }
                    }
                    None => self.recover_to_declaration_boundary(),
                }
                continue;
            }
            let keyword = match self.peek_kind() {
                Some(TokenKind::Keyword(k))
                    if matches!(
                        k.as_str(),
                        "struct" | "unit" | "extend" | "type" | "interface"
                    ) =>
                {
                    k.clone()
                }
                // File-level `define` constants, macro definitions and
                // `import` lists live in the global scope; they are
                // represented as members of an `extend global`
                // pseudo-declaration.
                Some(TokenKind::Keyword(k)) if k.as_str() == "import" => {
                    let (gstart, _) = self.current_span();
                    let Some(members) = self.parse_import() else {
                        continue;
                    };
                    let gend = self.last_end();
                    match declarations.last_mut() {
                        Some(last)
                            if last.kind == DeclarationKind::Extend && last.name == "global" =>
                        {
                            last.members.extend(members);
                        }
                        _ => declarations.push(Declaration {
                            kind: DeclarationKind::Extend,
                            name: "global".to_owned(),
                            name_span: (gstart, gstart),
                            underlying: None,
                            subtype_range: None,
                            template_params: Vec::new(),
                            template_conditions: Vec::new(),
                            template_extend: None,
                            packaged: false,
                            like: None,
                            like_span: None,
                            like_type: None,
                            bases: Vec::new(),
                            implements: Vec::new(),
                            modifiers: Vec::new(),
                            annotations: Vec::new(),
                            members,
                            span: (gstart, gend),
                        }),
                    }
                    continue;
                }
                Some(TokenKind::Keyword(k)) if k.as_str() == "define" => {
                    let (gstart, _) = self.current_span();
                    let members = if self.peek_second_is_punct("<") {
                        self.parse_macro_definition().map(|m| vec![m])
                    } else {
                        self.parse_define().map(|m| vec![m])
                    };
                    let Some(mut members) = members else {
                        pending_annotations.clear();
                        continue;
                    };
                    // A macro definition can carry annotations (clause
                    // 35.3); a constant `define` cannot — an attachment
                    // before a constant `define` was already rejected
                    // at collection, so pending annotations here always
                    // belong to the macro.
                    if !pending_annotations.is_empty()
                        && let Some(Member::Macro(macro_decl)) = members.last_mut()
                    {
                        macro_decl.annotations = std::mem::take(&mut pending_annotations);
                    }
                    let gend = self.last_end();
                    match declarations.last_mut() {
                        Some(last)
                            if last.kind == DeclarationKind::Extend && last.name == "global" =>
                        {
                            last.members.extend(members);
                        }
                        _ => declarations.push(Declaration {
                            kind: DeclarationKind::Extend,
                            name: "global".to_owned(),
                            name_span: (gstart, gstart),
                            underlying: None,
                            subtype_range: None,
                            template_params: Vec::new(),
                            template_conditions: Vec::new(),
                            template_extend: None,
                            packaged: false,
                            like: None,
                            like_span: None,
                            like_type: None,
                            bases: Vec::new(),
                            implements: Vec::new(),
                            modifiers: Vec::new(),
                            annotations: Vec::new(),
                            members,
                            span: (gstart, gend),
                        }),
                    }
                    continue;
                }
                // `sequence NAME using item = T, created_driver = D,
                // created_kind = K;` — synthesizes the kind type (with
                // MAIN), the sequencer unit (item_done event +
                // get_next_item) and the sequence struct; execution-side
                // sequence scheduling is a later milestone.
                Some(TokenKind::Keyword(k)) if k.as_str() == "sequence" => {
                    if let Some(synthesized) = self.parse_sequence_declaration() {
                        declarations.extend(synthesized);
                    }
                    continue;
                }
                // `[package] annotation @name { .. };` (clause 35.2) —
                // a struct-like type in the type namespace. The
                // annotation-body restrictions (only fields and
                // methods, scalar/string/set field types) are checked
                // in `check.rs` (E0137, E0138).
                Some(TokenKind::Keyword(k)) if k.as_str() == "annotation" => {
                    if let Some(mut declaration) = self.parse_annotation_declaration(false) {
                        declaration.packaged = packaged;
                        declaration.annotations = std::mem::take(&mut pending_annotations);
                        packaged = false;
                        declarations.push(declaration);
                    } else {
                        packaged = false;
                        pending_annotations.clear();
                    }
                    continue;
                }
                // `repeatable` is only a prefix of the annotation
                // declaration (clause 35.2); elsewhere it stays the
                // stray keyword it always was.
                Some(TokenKind::Keyword(k))
                    if k.as_str() == "repeatable" && self.peek_second_is_word("annotation") =>
                {
                    self.bump(); // 'repeatable'
                    if let Some(mut declaration) = self.parse_annotation_declaration(true) {
                        declaration.packaged = packaged;
                        declaration.annotations = std::mem::take(&mut pending_annotations);
                        packaged = false;
                        declarations.push(declaration);
                    } else {
                        packaged = false;
                        pending_annotations.clear();
                    }
                    continue;
                }
                // `numeric_type T: S;` (clause 5.8.4) — the plain
                // custom numeric type: values of `T` take their operator
                // behavior from the `numeric_i` methods `S` implements
                // (T7.1). The `template numeric_type` form parses in
                // parse_template_declaration.
                Some(TokenKind::Keyword(k)) if k.as_str() == "numeric_type" => {
                    if let Some(mut declaration) = self.parse_numeric_type_declaration() {
                        declaration.packaged = packaged;
                        declaration.annotations = std::mem::take(&mut pending_annotations);
                        packaged = false;
                        declarations.push(declaration);
                    } else {
                        packaged = false;
                        pending_annotations.clear();
                    }
                    continue;
                }
                // `template (struct|unit) ...` (clause 8).
                Some(TokenKind::Keyword(k)) if k.as_str() == "template" => {
                    if let Some(mut declaration) = self.parse_template_declaration() {
                        declaration.packaged = packaged;
                        declaration.annotations = std::mem::take(&mut pending_annotations);
                        packaged = false;
                        declarations.push(declaration);
                    } else {
                        packaged = false;
                        pending_annotations.clear();
                    }
                    continue;
                }
                // `package` visibility prefix of the following
                // declaration (`package template struct ...`), recorded.
                Some(TokenKind::Keyword(k))
                    if k == "package"
                        && matches!(
                            self.peek_second_kind(),
                            Some(TokenKind::Keyword(k))
                                if matches!(
                                    k.as_str(),
                                    "template" | "struct" | "unit" | "extend" | "type"
                                        | "interface" | "annotation" | "repeatable"
                                        | "numeric_type"
                                )
                        ) =>
                {
                    self.bump();
                    packaged = true;
                    continue;
                }
                // `method_type NAME(params) [: type];` (clause 9.13): a
                // named method signature that method ports reference.
                // The word is contextual (it is not a lexer keyword), so
                // it opens a declaration only before a method name and
                // `(`.
                Some(TokenKind::Identifier(word))
                    if word == "method_type"
                        && matches!(
                            self.tokens.get(self.pos + 2).map(|t| &t.kind),
                            Some(TokenKind::Punctuation(p)) if p == "("
                        ) =>
                {
                    let declaration = self.parse_method_type_declaration();
                    let annotations = std::mem::take(&mut pending_annotations);
                    packaged = false;
                    if let Some(mut declaration) = declaration {
                        declaration.annotations = annotations;
                        declarations.push(declaration);
                    }
                    continue;
                }
                // File-level preprocessor directives: only `#define` /
                // `#undef` (clause 21.3 lists the conditional forms as
                // statement, struct-member and action positions, not
                // module level).
                Some(TokenKind::Punctuation(p)) if p == "#" => {
                    match self.peek_second_kind() {
                        Some(TokenKind::Keyword(k)) if k == "define" => {
                            self.parse_hash_directive(true);
                        }
                        Some(TokenKind::Identifier(w)) if w == "undef" => {
                            self.parse_hash_directive(true);
                        }
                        _ => {
                            self.error_here(
                                "E0117",
                                "expected '#define' or '#undef' at file level; the conditional directives are statement or struct-member forms",
                            );
                            self.recover_to_declaration_boundary();
                        }
                    }
                    continue;
                }
                // Clause 4.3.2: a bare `{ ... }` group of top-level
                // statements is pure syntax — no scope, no semantics. Its
                // contents splice into the enclosing list, so the group's
                // braces are consumed transparently and the existing
                // declaration dispatch parses the contents. Groups nest,
                // hence the depth tracking; a `}` at depth 0 keeps the
                // stray-brace diagnostic it always had.
                Some(TokenKind::Punctuation(p)) if p == "{" => {
                    self.module_group_depth += 1;
                    self.bump();
                    continue;
                }
                Some(TokenKind::Punctuation(p)) if p == "}" && self.module_group_depth > 0 => {
                    self.module_group_depth -= 1;
                    self.bump();
                    continue;
                }
                _ => {
                    self.error_here(
                        "E0101",
                        "expected 'struct', 'unit', 'extend' or 'type' declaration",
                    );
                    self.recover_to_declaration_boundary();
                    continue;
                }
            };
            let declaration = if keyword == "type" {
                let mut declaration = self.parse_type_declaration();
                // The annotations are consumed whether or not the
                // declaration parsed — a failed parse must not leave
                // them to attach to the next one.
                let annotations = std::mem::take(&mut pending_annotations);
                if let Some(d) = declaration.as_mut() {
                    d.packaged = packaged;
                    d.annotations = annotations;
                }
                packaged = false;
                declaration
            } else if keyword == "interface" {
                let mut declaration = self.parse_interface_declaration();
                let annotations = std::mem::take(&mut pending_annotations);
                if let Some(d) = declaration.as_mut() {
                    d.packaged = packaged;
                    d.annotations = annotations;
                }
                packaged = false;
                declaration
            } else {
                let mut declaration = self.parse_declaration(&keyword);
                let annotations = std::mem::take(&mut pending_annotations);
                if let Some(d) = declaration.as_mut() {
                    d.packaged = packaged;
                    d.annotations = annotations;
                }
                packaged = false;
                declaration
            };
            if let Some(declaration) = declaration {
                declarations.push(declaration);
            }
        }
        declarations
    }

    /// `sequence NAME using item = T, created_driver = D, created_kind
    /// = K;` — the specman sequence-declaration macro in source form.
    /// Synthesizes the declaration trio the rest of the language then
    /// sees: `type K: [MAIN];`, `unit D { event item_done;
    /// get_next_item(): T is empty; }` and `struct NAME;`. The sequence
    /// execution engine (do/handshake scheduling) is a later milestone.
    fn parse_sequence_declaration(&mut self) -> Option<Vec<Declaration>> {
        let start = self.current_span().0;
        self.bump(); // 'sequence'
        let (name, name_span) = self.expect_identifier("E0102", "expected the sequence name")?;
        self.expect_keyword_word("using")?;
        let mut item: Option<String> = None;
        let mut driver: Option<String> = None;
        let mut kind: Option<String> = None;
        loop {
            let option = self.take_word()?;
            self.expect_punct("=", "E0108", "expected '=' after the sequence option")?;
            let (value, _) = self.expect_type_name("expected the sequence option value")?;
            match option.as_str() {
                "item" => item = Some(value),
                "created_driver" => driver = Some(value),
                "created_kind" => kind = Some(value),
                _ => {
                    self.error_here("E0102", &format!("unknown sequence option '{option}'"));
                    return None;
                }
            }
            if !self.eat_punct(",") {
                break;
            }
        }
        self.expect_punct(";", "E0105", "expected ';' after the sequence declaration")?;
        let end = self.last_end();
        let Some(item) = item else {
            self.error_here("E0102", "the 'item' sequence option is required");
            return None;
        };
        let driver = driver.unwrap_or_else(|| format!("{name}_sequencer"));
        let kind = kind.unwrap_or_else(|| format!("{name}_kind_t"));
        let mut members = Vec::new();
        for option in ["created_kind", "created_driver", "item"] {
            let value = match option {
                "created_kind" => &kind,
                "created_driver" => &driver,
                _ => &item,
            };
            members.push(Member::Define {
                name: format!("{name}.{option}"),
                value: Some(Expr::StringLiteral {
                    value: value.clone(),
                    span: (start, end),
                }),
                span: (start, end),
            });
        }
        members.push(Member::Enumeral(crate::ast::Enumeral {
            name: "MAIN".to_owned(),
            name_span: (start, start),
            value: None,
        }));
        let enumerals = vec![members.pop().expect("MAIN enumeral")];
        // The predefined `kind` field selects a sequence variant (EX-14).
        // A generated sub-sequence is not the MAIN one unless constrained.
        members.push(Member::Field(Field {
            name: "kind".to_owned(),
            name_span: (start, start),
            ty: TypeExpr::Named {
                name: kind.clone(),
                span: (start, start),
            },
            physical: false,
            no_gen: false,
            range_gen: false,
            is_const: false,
            is_static: false,
            is_instance: false,
            is_inline: false,
            init: None,
            visibility: None,
            annotations: Vec::new(),
        }));
        members.push(Member::Constraint(KeepConstraint {
            expr: Expr::Binary {
                op: BinaryOp::NotEq,
                lhs: Box::new(Expr::Ident {
                    name: "kind".to_owned(),
                    span: (start, start),
                }),
                rhs: Box::new(Expr::Ident {
                    name: "MAIN".to_owned(),
                    span: (start, start),
                }),
                span: (start, start),
            },
            is_soft: true,
            is_bind: false,
            annotations: Vec::new(),
            span: (start, start),
        }));
        Some(vec![
            Declaration {
                kind: DeclarationKind::Type,
                name: kind,
                name_span: (start, start),
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: enumerals,
                span: (start, end),
            },
            Declaration {
                kind: DeclarationKind::Unit,
                name: driver,
                name_span: (start, start),
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: vec![
                    Member::Event(crate::ast::EventDecl {
                        name: "item_done".to_owned(),
                        name_span: (start, start),
                        trigger: None,
                        is_static: false,
                        annotations: Vec::new(),
                        span: (start, end),
                    }),
                    Member::Method(crate::ast::MethodDecl {
                        name: "get_next_item".to_owned(),
                        name_span: (start, start),
                        params: Vec::new(),
                        return_type: Some(TypeExpr::Named {
                            name: item,
                            span: (start, start),
                        }),
                        tcm_event: None,
                        modifier: None,
                        is_static: false,
                        annotations: Vec::new(),
                        body: Vec::new(),
                        span: (start, end),
                    }),
                ],
                span: (start, end),
            },
            Declaration {
                kind: DeclarationKind::Struct,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members,
                span: (start, end),
            },
        ])
    }

    /// Whether the token at the cursor can open a module-level entity
    /// an annotation may attach to (clause 35.3): a type
    /// declaration/extension (`struct`, `unit`, `extend`, `type`,
    /// `interface`), a template declaration/extension, a macro
    /// definition, a `method_type NAME(` declaration (clause 9.13), or a
    /// `package` prefix of one of the type/template forms. The
    /// `numeric_type` declaration form and C routine declarations of the
    /// clause's list do not parse in this implementation yet, so no
    /// attachment can precede them.
    fn peek_attachable_module_entity(&self) -> bool {
        match self.peek_kind() {
            Some(TokenKind::Identifier(word))
                if word == "method_type"
                    && matches!(
                        self.tokens.get(self.pos + 2).map(|t| &t.kind),
                        Some(TokenKind::Punctuation(p)) if p == "("
                    ) =>
            {
                true
            }
            Some(TokenKind::Keyword(k)) if k.as_str() == "package" => {
                matches!(
                    self.peek_second_kind(),
                    Some(TokenKind::Keyword(k)) if matches!(
                        k.as_str(),
                        "struct" | "unit" | "extend" | "type" | "interface" | "template"
                    )
                )
            }
            Some(TokenKind::Keyword(k)) => {
                matches!(
                    k.as_str(),
                    "struct" | "unit" | "extend" | "type" | "interface" | "template"
                ) || (k.as_str() == "define" && self.peek_second_is_punct("<"))
            }
            _ => false,
        }
    }

    /// `@name` / `@name(attr = const-exp, ...)` attachments (clause
    /// 35.3): one or more, each from its `@` to the attribute list's
    /// closing `)` (or the name's end without one). The attribute
    /// values are constant expressions, recorded as written.
    fn parse_attached_annotations(&mut self) -> Option<Vec<crate::ast::Annotation>> {
        let mut annotations = Vec::new();
        while self.at_punct("@") {
            let start = self.current_span().0;
            self.bump(); // '@'
            let (name, _) = self.expect_word("E0102", "expected the annotation name after '@'")?;
            let mut attrs = Vec::new();
            if self.eat_punct("(") {
                loop {
                    let (attr, _) =
                        self.expect_word("E0102", "expected an attribute name in the annotation")?;
                    self.expect_punct(
                        "=",
                        "E0108",
                        "expected '=' after the annotation attribute name",
                    )?;
                    let value = self.parse_expr()?;
                    attrs.push((attr, value));
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                self.expect_punct(
                    ")",
                    "E0110",
                    "expected ')' to close the annotation attributes",
                )?;
            }
            let end = self.last_end();
            annotations.push(crate::ast::Annotation {
                name,
                attrs,
                span: (start, end),
            });
        }
        Some(annotations)
    }

    /// `method_type NAME(params) [: type];` (clause 9.13): the
    /// signature is recorded as the single body-less method member of a
    /// [`DeclarationKind::MethodType`] declaration, so parameters and the
    /// return type reuse the method grammar.
    fn parse_method_type_declaration(&mut self) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'method_type'
        let saved_interface_body = self.interface_body;
        self.interface_body = true;
        let signature = self.parse_method();
        self.interface_body = saved_interface_body;
        let Some(Member::Method(method)) = signature else {
            self.recover_to_declaration_boundary();
            return None;
        };
        let end = self.last_end();
        Some(Declaration {
            kind: DeclarationKind::MethodType,
            name: method.name.clone(),
            name_span: method.name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases: Vec::new(),
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members: vec![Member::Method(method)],
            span: (start, end),
        })
    }

    /// `[package] [repeatable] annotation @name { member; ... };`
    /// (clause 35.2): a struct-like type in the type namespace. The
    /// members are recorded as written; the annotation-body
    /// restrictions (only fields and methods, scalar/string/set field
    /// types, no static fields, no access modifiers, `init()` not
    /// extended, no `new`) are checked in `check.rs` (E0137, E0138 and
    /// the E0113-coded shapes).
    fn parse_annotation_declaration(&mut self, repeatable: bool) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'annotation'
        self.expect_punct("@", "E0106", "expected '@' before the annotation name")?;
        let (name, name_span) = self.expect_word("E0102", "expected the annotation name")?;
        if self
            .expect_punct("{", "E0106", "expected '{' to open the annotation body")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind: DeclarationKind::Annotation { repeatable },
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, self.eof),
            });
        }
        let members = self.parse_member_list();
        // e convention writes the closing brace as `};`; the semicolon is
        // accepted but not required.
        self.eat_punct(";");
        let end = self.last_end();
        Some(Declaration {
            kind: DeclarationKind::Annotation { repeatable },
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases: Vec::new(),
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members,
            span: (start, end),
        })
    }

    /// `template (struct|unit|interface|numeric_type|extend) name of
    /// (params) [like base] [implementing I, ...] [conditions { ... }]
    /// { members };` (clauses 8.2, 8.5, 8.6) — and the clause 8.4
    /// `template numeric_type name of (params): impl-struct of (...);`
    /// form, whose head closes with the impl-struct type and a
    /// semicolon instead of a body. The parameters are recorded (type
    /// and value parameters, 8.5.2); a template extension (8.6) records
    /// its entry list in `template_extend` — the elaborator applies it
    /// to the instances whose actuals match the entries, the categories
    /// and the conditions, not by name composition. A parameterized
    /// base type (`like container of <type>`) lands in `like` (the base
    /// name) and `like_type` (the full expression); a template
    /// interface's bases are the comma list recorded in `bases`, each
    /// possibly parameterised over the formals (`like I, J of <t'type>`,
    /// clause 8.3) and substituted at instantiation (8.7).
    fn parse_template_declaration(&mut self) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'template'
        let kind = match self.peek_kind() {
            Some(TokenKind::Keyword(k)) if k == "struct" => DeclarationKind::Struct,
            Some(TokenKind::Keyword(k)) if k == "unit" => DeclarationKind::Unit,
            // `template interface name of (params) like I, J of <t'type>`
            // (clause 8.3): a template interface's instances are
            // interfaces.
            Some(TokenKind::Keyword(k)) if k == "interface" => DeclarationKind::Interface,
            // `template numeric_type name of (params): impl of (...)`
            // (clause 8.4): recorded; the operator machinery is a later
            // milestone.
            Some(TokenKind::Keyword(k)) if k == "numeric_type" => DeclarationKind::NumericType,
            // `template extend name of (entries) { .. };` (clause 8.6).
            Some(TokenKind::Keyword(k)) if k == "extend" => DeclarationKind::Extend,
            _ => {
                self.error_here(
                    "E0101",
                    "expected 'struct', 'unit', 'interface', 'numeric_type' or 'extend' after 'template'",
                );
                self.recover_to_declaration_boundary();
                return None;
            }
        };
        let template_extend = kind == DeclarationKind::Extend;
        self.bump(); // 'struct' | 'unit' | 'interface' | 'numeric_type' | 'extend'
        let (name, name_span) = self.expect_identifier("E0102", "expected the template name")?;
        self.expect_keyword_word("of")?;
        let mut template_params: Vec<crate::ast::TemplateParam> = Vec::new();
        let mut extend_entries: Vec<crate::ast::TemplateExtendEntry> = Vec::new();
        if self.eat_punct("(") {
            if self.eat_punct(")") {
                if template_extend {
                    // Clause 8.6: an extension's parameter list must
                    // name at least one entry — an all-empty list has
                    // nothing to match against (the plan's E0128).
                    self.diagnostics.push(Diagnostic::new(
                        "E0128",
                        "template extend: at least one parameter must be a <tag'type>/<tag'exp> parameter",
                        name_span.0,
                        name_span.1,
                    ));
                } else {
                    self.error_here("E0102", "expected a template parameter");
                }
            } else {
                loop {
                    if template_extend {
                        extend_entries.push(self.parse_template_extend_entry()?);
                    } else {
                        template_params.push(self.parse_template_param()?);
                    }
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                self.expect_punct(
                    ")",
                    "E0110",
                    "expected ')' to close the template parameters",
                )?;
            }
        } else if template_extend {
            extend_entries.push(self.parse_template_extend_entry()?);
        } else {
            template_params.push(self.parse_template_param()?);
        }
        // 8.5.4: defaults must be trailing — a defaulted parameter
        // cannot be followed by one without.
        let mut defaulted_seen = false;
        for param in &template_params {
            if param.default.is_some() {
                defaulted_seen = true;
            } else if defaulted_seen {
                self.diagnostics.push(Diagnostic::new(
                    "E0129",
                    "a parameter with a default cannot be followed by one without",
                    param.name_span.0,
                    param.name_span.1,
                ));
            }
        }
        let mut like = None;
        let mut like_span = None;
        let mut like_type = None;
        let mut bases: Vec<(TypeExpr, Span)> = Vec::new();
        if kind == DeclarationKind::Interface {
            // Clause 8.3: `template interface name of (params) like I,
            // J of <t'type>` — a comma list of bases, each possibly
            // parameterised over the formals; substituted at
            // instantiation (8.7).
            if self.eat_keyword("like") {
                loop {
                    let base = self.parse_type()?;
                    let base_span = base.span();
                    bases.push((base, base_span));
                    if !self.eat_punct(",") {
                        break;
                    }
                }
            }
        } else if !template_extend && self.eat_keyword("like") {
            let base = self.parse_type()?;
            like_span = Some(base.span());
            like = match &base {
                TypeExpr::Named { name, .. } | TypeExpr::TemplateRef { name, .. } => {
                    Some(name.clone())
                }
                _ => None,
            };
            like_type = Some(base);
        }
        // `implementing I1, I2 of <t'type>, ...` (clauses 6.3, 8.2.3):
        // the implemented interfaces as written — concrete or
        // parameterised over the template's parameters; substitution
        // happens on instantiation (8.7).
        let mut implements: Vec<TypeExpr> = Vec::new();
        if self.eat_keyword("implementing") {
            loop {
                implements.push(self.parse_type()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        // `conditions { bool-exp; ... }` (clause 8.5.3): constant
        // expressions over the value parameters, after the
        // base/implementing clauses and before the body. On an
        // extension the conditions bound which instances it applies to.
        let mut conditions: Vec<Expr> = Vec::new();
        if self.eat_keyword("conditions") {
            self.expect_punct("{", "E0106", "expected '{' to open the conditions")?;
            loop {
                if self.at_punct("}") || self.peek().is_none() {
                    break;
                }
                conditions.push(self.parse_expr()?);
                if !self.eat_punct(";") {
                    break;
                }
            }
            self.expect_punct("}", "E0107", "expected '}' to close the conditions")?;
        }
        let template_extend_spec = if template_extend {
            Some(crate::ast::TemplateExtendSpec {
                entries: extend_entries,
            })
        } else {
            None
        };
        // Clause 8.4: a template numeric_type's head closes with the
        // impl-struct reference and a semicolon — no body.
        if kind == DeclarationKind::NumericType {
            self.expect_punct(":", "E0103", "expected ':' before the impl-struct type")?;
            let underlying = self.parse_type()?;
            self.expect_punct(
                ";",
                "E0105",
                "expected ';' after the numeric_type declaration",
            )?;
            let end = self.last_end();
            return Some(Declaration {
                kind,
                name,
                name_span,
                underlying: Some(underlying),
                subtype_range: None,
                template_params,
                template_conditions: conditions,
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases,
                implements,
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, end),
            });
        }
        if self
            .expect_punct("{", "E0106", "expected '{' to open the declaration body")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params,
                template_conditions: conditions,
                template_extend: template_extend_spec,
                packaged: false,
                like,
                like_span,
                like_type,
                bases,
                implements,
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, self.eof),
            });
        }
        let members = if kind == DeclarationKind::Interface {
            // Clause 6.13 body mode: a template interface's members are
            // signatures, like a plain interface's.
            let saved_interface_body = self.interface_body;
            self.interface_body = true;
            let members = self.parse_member_list();
            self.interface_body = saved_interface_body;
            members
        } else {
            self.parse_member_list()
        };
        self.eat_punct(";");
        let end = self.last_end();
        Some(Declaration {
            kind,
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params,
            template_conditions: conditions,
            template_extend: template_extend_spec,
            packaged: false,
            like,
            like_span,
            like_type,
            bases,
            implements,
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members,
            span: (start, end),
        })
    }

    /// One template parameter (clauses 8.2, 8.5.2, 8.5.3): a type
    /// parameter `<[tag']type[: category]> [= default-type]` or a value
    /// parameter `<[tag']exp>: scalar-type [= default-value]`. The
    /// in-bracket word after `'` selects the kind — `exp` is the value
    /// form, `type` the plain type form, any other word the 2016
    /// category form (`<key'scalar>`); the 2019 `: category` suffix on
    /// a type parameter records the same constraint. A value parameter
    /// requires the `: scalar-type` suffix (E0126) and takes a
    /// constant-expression default. The full bracket text (`key'type`,
    /// `depth'exp`) is the parameter's name — the spelling the body's
    /// formals use.
    fn parse_template_param(&mut self) -> Option<crate::ast::TemplateParam> {
        self.expect_punct("<", "E0106", "expected '<' to open the template parameter")?;
        let (tag, name_span) = self.expect_word("E0102", "expected the parameter name")?;
        let mut name = tag;
        let mut bracket_category: Option<String> = None;
        if self.eat_punct("'") {
            let (word, _) = self.expect_word("E0102", "expected the parameter category")?;
            name.push('\'');
            name.push_str(&word);
            if word != "type" {
                bracket_category = Some(word);
            }
        }
        self.expect_punct(">", "E0107", "expected '>' to close the template parameter")?;
        let is_value = name.ends_with("'exp") || name == "exp";
        if is_value {
            // Clause 8.5.2: a value parameter names its scalar type —
            // `<tag'exp>: scalar-type`. Missing or non-scalar → E0126.
            let scalar = if self.eat_punct(":") {
                let scalar = self.parse_type()?;
                let scalar_shaped =
                    matches!(scalar, TypeExpr::Scalar { .. } | TypeExpr::Named { .. });
                if !scalar_shaped {
                    self.diagnostics.push(Diagnostic::new(
                        "E0126",
                        "template value parameter requires a scalar type",
                        scalar.span().0,
                        scalar.span().1,
                    ));
                }
                scalar
            } else {
                let (start, end) = self.current_span();
                self.diagnostics.push(Diagnostic::new(
                    "E0126",
                    "template value parameter requires a scalar type",
                    start,
                    end,
                ));
                // A placeholder keeps the parameter a value parameter;
                // the actual's constant type is checked at
                // instantiation.
                TypeExpr::Named {
                    name: "int".to_owned(),
                    span: (start, end),
                }
            };
            let default = if self.eat_punct("=") {
                Some(crate::ast::TemplateDefault::Value(self.parse_expr()?))
            } else {
                None
            };
            return Some(crate::ast::TemplateParam {
                name,
                name_span,
                category: None,
                kind: crate::ast::TemplateParamKind::Value { scalar },
                default,
            });
        }
        // The 2019 `: category` suffix (8.5.3) on a type parameter.
        let category = if self.eat_punct(":") {
            let (word, _) = self.expect_word("E0102", "expected the parameter category")?;
            Some(word)
        } else {
            bracket_category
        };
        let default = if self.eat_punct("=") {
            Some(crate::ast::TemplateDefault::Type(self.parse_type()?))
        } else {
            None
        };
        Some(crate::ast::TemplateParam {
            name,
            name_span,
            category,
            kind: crate::ast::TemplateParamKind::Type,
            default,
        })
    }

    /// One entry of a `template extend` parameter list (clause 8.6): a
    /// parameter form (`<tag'type[: category]>` or
    /// `<tag'exp>: scalar-type`) that binds the instance's actual, or a
    /// concrete `type-name` / `constant-value` that constrains the
    /// match.
    fn parse_template_extend_entry(&mut self) -> Option<crate::ast::TemplateExtendEntry> {
        if self.at_punct("<") {
            let param = self.parse_template_param()?;
            return Some(match param.kind {
                crate::ast::TemplateParamKind::Type => crate::ast::TemplateExtendEntry::TypeParam {
                    name: param.name,
                    category: param.category,
                },
                crate::ast::TemplateParamKind::Value { scalar } => {
                    crate::ast::TemplateExtendEntry::ValueParam {
                        name: param.name,
                        scalar,
                    }
                }
            });
        }
        if matches!(self.peek_kind(), Some(TokenKind::Number(_)))
            || matches!(self.peek_kind(), Some(TokenKind::StringLiteral(_)))
            || self.at_keyword("TRUE")
            || self.at_keyword("FALSE")
            || self.at_punct("-")
            || self.at_punct("(")
        {
            return Some(crate::ast::TemplateExtendEntry::Constant(
                self.parse_expr()?,
            ));
        }
        Some(crate::ast::TemplateExtendEntry::Concrete(
            self.parse_type()?,
        ))
    }

    /// One argument of a template instantiation (`fifo of (byte, 8)`,
    /// clause 8.5.2): a type (the `of` form's original reading) or —
    /// for a value parameter — a constant expression. Literals and
    /// leading sign/parenthesis tokens open a constant expression; a
    /// leading `<` is a formal; everything else parses as a type.
    fn parse_template_argument(&mut self) -> Option<TypeExpr> {
        if self.at_punct("<") {
            return self.parse_type();
        }
        let value_shaped = matches!(
            self.peek_kind(),
            Some(TokenKind::Number(_)) | Some(TokenKind::StringLiteral(_))
        ) || self.at_keyword("TRUE")
            || self.at_keyword("FALSE")
            || self.at_punct("-")
            || self.at_punct("(");
        if value_shaped {
            let span = self.current_span();
            let expr = self.parse_expr()?;
            let end = self.last_end();
            return Some(TypeExpr::Value {
                expr: Box::new(expr),
                span: (span.0, end),
            });
        }
        self.parse_type()
    }

    /// `type name: [ENUMERAL [= expr] , ..];` or the clause 5 scalar
    /// form `type name: <type>;` (`type addr_t: int (bits: 8);`), with
    /// the optional range qualification of a numeric subtype
    /// (`type small: uint [0..7];` — clause 5.2.3.1) — the underlying
    /// representation and the range are recorded; distinct-type
    /// semantics and range narrowing over them are a later milestone.
    /// `numeric_type T: S;` (clause 5.8.4) — the plain custom numeric
    /// type: values of `T` take their operator behavior from the
    /// `numeric_i` methods `S` implements (T7.1; the base must be a
    /// struct implementing `numeric_i` of `(S, is-signed, bit-size)` —
    /// clause 31.4 — which `check.rs` reports as `E0132`). The
    /// implementing-struct reference records in `underlying`, like the
    /// `template numeric_type` form's.
    fn parse_numeric_type_declaration(&mut self) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'numeric_type'
        let (name, name_span) = self.expect_type_name("expected the numeric_type name")?;
        self.expect_punct(
            ":",
            "E0103",
            "expected ':' before the implementing struct type",
        )?;
        let underlying = self.parse_type()?;
        self.expect_punct(
            ";",
            "E0105",
            "expected ';' after the numeric_type declaration",
        )?;
        let end = self.last_end();
        Some(Declaration {
            kind: DeclarationKind::NumericType,
            name,
            name_span,
            underlying: Some(underlying),
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases: Vec::new(),
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members: Vec::new(),
            span: (start, end),
        })
    }

    /// The enumerals between `[` and `]`, `name [= value]` each.
    fn parse_enumeral_members(&mut self) -> Option<Vec<Member>> {
        let mut members = Vec::new();
        loop {
            if self.at_punct("]") || self.peek().is_none() {
                break;
            }
            let Some((enumeral_name, enumeral_span)) =
                self.expect_identifier("E0102", "expected an enumeral name")
            else {
                break;
            };
            let value = if self.eat_punct("=") {
                Some(self.parse_expr()?)
            } else {
                None
            };
            members.push(Member::Enumeral(Enumeral {
                name: enumeral_name,
                name_span: enumeral_span,
                value,
            }));
            if !self.eat_punct(",") {
                break;
            }
        }
        Some(members)
    }

    /// The `[..];` of an enumerated type extension, after its `:`.
    fn parse_enum_extension(
        &mut self,
        start: Position,
        name: String,
        name_span: (Position, Position),
    ) -> Option<Declaration> {
        self.expect_punct("[", "E0106", "expected '[' to open the enumeral list")?;
        let members = self.parse_enumeral_members()?;
        self.expect_punct("]", "E0107", "expected ']' to close the enumeral list")?;
        self.expect_punct(";", "E0105", "expected ';' after the type extension")?;
        Some(Declaration {
            kind: DeclarationKind::Extend,
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases: Vec::new(),
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members,
            span: (start, self.last_end()),
        })
    }

    fn parse_type_declaration(&mut self) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'type'
        let (name, name_span) = self.expect_identifier("E0102", "expected type name")?;
        self.expect_punct(":", "E0103", "expected ':' after the type name")?;
        if !self.at_punct("[") {
            // Scalar/list type declaration: record the representation.
            let underlying = self.parse_type()?;
            // The range qualification is legal on a scalar base; after
            // a named base it parses too, so the well-formedness pass
            // can name the rule it breaks — a custom numeric type
            // cannot have subtypes (5.8.4's honest error, T7.1) and no
            // other named type takes a range. Any other underlying
            // shape stays a syntax error.
            let subtype_range = if matches!(
                underlying,
                TypeExpr::Scalar { .. } | TypeExpr::Named { .. } | TypeExpr::TemplateRef { .. }
            ) {
                self.parse_subtype_range()?
            } else {
                None
            };
            self.expect_punct(";", "E0105", "expected ';' after the type declaration")?;
            let end = self.last_end();
            return Some(Declaration {
                kind: DeclarationKind::Type,
                name,
                name_span,
                underlying: Some(underlying),
                subtype_range,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, end),
            });
        }
        if self
            .expect_punct("[", "E0106", "expected '[' to open the enumeral list")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind: DeclarationKind::Type,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, self.eof),
            });
        }
        let members = self.parse_enumeral_members()?;
        if self
            .expect_punct("]", "E0107", "expected ']' to close the enumeral list")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind: DeclarationKind::Type,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members,
                span: (start, self.last_end()),
            });
        }
        // Optional storage width: `type e: [A, B] (bits: 4);` — accepted
        // for syntax compatibility; scalar sizing of enumerals is not
        // modeled yet.
        if self.eat_punct("(") {
            self.eat_keyword("bits");
            self.expect_punct(":", "E0103", "expected ':' after 'bits'")?;
            self.parse_expr()?;
            self.expect_punct(")", "E0110", "expected ')' after the width")?;
        }
        if self
            .expect_punct(";", "E0105", "expected ';' after the type declaration")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind: DeclarationKind::Type,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases: Vec::new(),
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members,
                span: (start, self.last_end()),
            });
        }
        let end = self.last_end();
        Some(Declaration {
            kind: DeclarationKind::Type,
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases: Vec::new(),
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members,
            span: (start, end),
        })
    }

    /// `[low..high]` — the range qualification of a numeric subtype
    /// declaration (clause 5.2.3.1's subtypes over scalar bases). The
    /// qualification is recorded on the declaration; the well-formedness
    /// check rejects the forms derived from `longint`/`longuint` (E0207).
    /// Returns `None` when no `[` follows (the common case), so callers
    /// can chain it with `?`.
    fn parse_subtype_range(&mut self) -> Option<Option<(Expr, Expr)>> {
        if !self.at_punct("[") {
            return Some(None);
        }
        self.expect_punct("[", "E0106", "expected '[' to open the subtype range")?;
        let low = self.parse_expr()?;
        self.expect_punct("..", "E0108", "expected '..' in the subtype range")?;
        let high = self.parse_expr()?;
        self.expect_punct("]", "E0107", "expected ']' to close the subtype range")?;
        Some(Some((low, high)))
    }

    /// `(bits: <expr>)` — the width specification after a scalar base
    /// type (clause 5.2.3.2). The caller has checked the opening `(`.
    fn parse_scalar_width(&mut self) -> Option<Box<Expr>> {
        self.bump(); // '('
        if !self.eat_keyword("bits") {
            self.error_here("E0111", "expected 'bits' in width specification");
            return None;
        }
        self.expect_punct(":", "E0103", "expected ':' after 'bits'")?;
        // `int(bits: *)` / `uint(bits: *)` — the unbounded-width
        // spelling (clause 5.2.3.1's `bits` BNF alternative). The `*`
        // is otherwise the multiplication operator, so it is matched
        // here ahead of the expression parser and recorded as a marker
        // identifier the width helpers read: `width_bits` and the 5.6.3
        // operand classification treat the star width as unbounded.
        let expr = if self.at_punct("*") {
            let (star_start, star_end) = self.current_span();
            self.bump();
            Expr::Ident {
                name: "*".to_owned(),
                span: (star_start, star_end),
            }
        } else {
            self.parse_expr()?
        };
        self.expect_punct(")", "E0110", "expected ')' after width specification")?;
        Some(Box::new(expr))
    }

    /// `[package] interface name [like base1, base2, ...] { signature; ... };`
    /// (clause 6.13). An interface declares a named collection of method
    /// signatures — no bodies (the `interface_body` parser mode lets
    /// `parse_method` accept the body-less `name(params): ret;` shape) —
    /// and may inherit several interfaces, whose members it includes.
    /// Non-signature members parse structurally and are rejected by
    /// `check.rs` (E0125); extending an interface is rejected there too
    /// (E0124). The bases are recorded in `Declaration::bases`.
    fn parse_interface_declaration(&mut self) -> Option<Declaration> {
        let start = self.current_span().0;
        self.bump(); // 'interface'
        let (name, name_span) = self.expect_type_name("expected the interface name")?;
        let mut bases: Vec<(TypeExpr, Span)> = Vec::new();
        if self.eat_keyword("like") {
            loop {
                // Each base is a type name; the full spelling is kept so
                // a parameterised base of a template interface can be
                // recorded (clause 8.3) — a plain base is a `Named`.
                let base = self.parse_type()?;
                let base_span = base.span();
                bases.push((base, base_span));
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        if self
            .expect_punct("{", "E0106", "expected '{' to open the interface body")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind: DeclarationKind::Interface,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like: None,
                like_span: None,
                like_type: None,
                bases,
                implements: Vec::new(),
                modifiers: Vec::new(),
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, self.eof),
            });
        }
        // Interface bodies hold method signatures: `parse_method` accepts
        // the body-less form while the flag is set.
        let saved_interface_body = self.interface_body;
        self.interface_body = true;
        let members = self.parse_member_list();
        self.interface_body = saved_interface_body;
        // e convention writes the closing brace as `};`; the semicolon is
        // accepted but not required.
        self.eat_punct(";");
        let end = self.last_end();
        Some(Declaration {
            kind: DeclarationKind::Interface,
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like: None,
            like_span: None,
            like_type: None,
            bases,
            implements: Vec::new(),
            modifiers: Vec::new(),
            annotations: Vec::new(),
            members,
            span: (start, end),
        })
    }

    fn parse_declaration(&mut self, keyword: &str) -> Option<Declaration> {
        let start = self.current_span().0;
        let kind = match keyword {
            "struct" => DeclarationKind::Struct,
            "unit" => DeclarationKind::Unit,
            "extend" => DeclarationKind::Extend,
            _ => unreachable!("caller validated the keyword"),
        };
        self.bump();
        // When-modifier prefixes qualify the extended subtype (`extend
        // imm cpu_instr_s`, `extend ACTIVE TX uart_agent_u`). The
        // declared name is always the LAST word before `{` or `like`,
        // so every preceding word is a modifier (`value'id` pairs are
        // flattened to their two words). Modifiers are recorded but
        // when-scoping of extensions is not modeled yet.
        let mut modifiers = Vec::new();
        let (name, name_span) = if kind == DeclarationKind::Extend && self.at_identifier() {
            let mut words: Vec<Vec<(String, (Position, Position))>> = Vec::new();
            while self.at_identifier() {
                let Some(Token {
                    kind: word_kind,
                    start: ws,
                    end: we,
                }) = self.peek().cloned()
                else {
                    break;
                };
                let word = match word_kind {
                    TokenKind::Identifier(text) => text,
                    TokenKind::Keyword(text) if text == "global" => text,
                    _ => break,
                };
                self.bump();
                let mut parts = vec![(word, (ws, we))];
                if self.eat_punct("'") {
                    let (id, id_span) =
                        self.expect_identifier("E0102", "expected an id after the modifier quote")?;
                    parts.push((id, id_span));
                }
                words.push(parts);
            }
            // The final word run is the type name.
            let last = words.pop().expect("checked at_identifier above");
            for parts in words {
                modifiers.extend(parts.into_iter().map(|(word, _)| word));
            }
            let (name, name_span) = last.into_iter().next().expect("non-empty run");
            (name, name_span)
        } else {
            self.expect_type_name("expected declaration name")?
        };
        // Clause 4.4.2.2 (2019): extensions of `global` are reserved for
        // the implementation, so user code shall not write `extend
        // global`; the parser keeps it an error (the conservative
        // reading — an implementation-provided extension is not a user
        // extension). The parser's own `extend global`
        // pseudo-declaration (the holder of file-level `define`/`import`
        // members) is built in `parse_program` and never passes through
        // here.
        if kind == DeclarationKind::Extend && name == "global" {
            self.diagnostics.push(Diagnostic::new(
                "E0116",
                "extending 'global' is reserved for the implementation (clause 4.4.2.2)",
                name_span.0,
                name_span.1,
            ));
            self.recover_to_declaration_boundary();
            return None;
        }
        // `extend <enum type>: [A, B = 3];` (clause 5.8.3): the new
        // enumerals join the declared type at elaboration (EX-14).
        if kind == DeclarationKind::Extend && modifiers.is_empty() && self.eat_punct(":") {
            return self.parse_enum_extension(start, name, name_span);
        }
        let mut like = None;
        let mut like_span = None;
        let mut like_type = None;
        if self.eat_keyword("like") {
            // The base may be a template instance (`like linked_list of
            // packet`, clause 8.7); the full type is recorded alongside
            // the base name.
            let base = self.parse_type()?;
            like_span = Some(base.span());
            like = match &base {
                TypeExpr::Named { name, .. } | TypeExpr::TemplateRef { name, .. } => {
                    Some(name.clone())
                }
                _ => None,
            };
            like_type = Some(base);
        }
        // `implementing I1, I2, ...` (clause 6.3, 31.4): the interfaces
        // this struct/unit (or extend target) implements, in written
        // order, as written — a template interface instance
        // (`I of int`) is a legal target (clause 8.7). Elaboration
        // composes them per type; the conformance and conflict checks
        // live in `check.rs`.
        let mut implements = Vec::new();
        if self.eat_keyword("implementing") {
            loop {
                implements.push(self.parse_type()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        if self
            .expect_punct("{", "E0106", "expected '{' to open the declaration body")
            .is_none()
        {
            self.recover_to_declaration_boundary();
            return Some(Declaration {
                kind,
                name,
                name_span,
                underlying: None,
                subtype_range: None,
                template_params: Vec::new(),
                template_conditions: Vec::new(),
                template_extend: None,
                packaged: false,
                like_type,
                like,
                like_span,
                bases: Vec::new(),
                implements,
                modifiers,
                annotations: Vec::new(),
                members: Vec::new(),
                span: (start, self.eof),
            });
        }
        let members = self.parse_member_list();
        // e convention writes the closing brace as `};`; the semicolon is
        // accepted but not required.
        self.eat_punct(";");
        let end = self.last_end();
        Some(Declaration {
            kind,
            name,
            name_span,
            underlying: None,
            subtype_range: None,
            template_params: Vec::new(),
            template_conditions: Vec::new(),
            template_extend: None,
            packaged: false,
            like_type,
            like,
            like_span,
            bases: Vec::new(),
            implements,
            modifiers,
            annotations: Vec::new(),
            members,
            span: (start, end),
        })
    }

    /// Members up to (and including) the closing `}` of the enclosing
    /// declaration, `when` body or clause 4.3.3 member group.
    fn parse_member_list(&mut self) -> Vec<Member> {
        let mut members = Vec::new();
        loop {
            if self.peek().is_none() {
                self.error_here("E0107", "expected '}' to close the declaration body");
                break;
            }
            if self.at_punct("}") {
                self.bump();
                break;
            }
            let before = self.pos;
            if let Some(mut parsed) = self.parse_member() {
                members.append(&mut parsed);
            }
            if self.pos == before {
                // No progress: the member parser errored and its recovery
                // stopped at a boundary token it does not consume (a `}`
                // or a declaration keyword). Force past it so the loop
                // terminates; the recorded diagnostics are authoritative.
                self.bump();
            }
        }
        members
    }

    /// One member often produces several AST members (`a, b: uint;` is two
    /// fields), hence the vector.
    fn parse_member(&mut self) -> Option<Vec<Member>> {
        // `@name` attachments before a struct/interface member (clause
        // 35.3): the attachments precede the member declaration, and a
        // name group's every field carries them. A `when` block cannot
        // carry an annotation (E0140); members the clause's list does
        // not name (`import`, a constant `define`, a preprocessor
        // directive) are rejected rather than silently dropping the
        // attachment.
        if self.at_punct("@") {
            let Some(annotations) = self.parse_attached_annotations() else {
                self.recover_to_member_boundary();
                return None;
            };
            if self.at_keyword("when") {
                let span = annotations[0].span;
                self.diagnostics.push(Diagnostic::new(
                    "E0140",
                    "an annotation cannot be attached to a when block (clause 35.3)",
                    span.0,
                    span.1,
                ));
                // Recovery skips the whole when block — its modifiers
                // and brace-balanced body — so the member loop resumes
                // at the enclosing body's boundary, not at the when
                // body's `}`.
                self.bump(); // 'when'
                while self.peek().is_some() && !self.at_punct("{") && !self.at_punct(";") {
                    self.bump();
                }
                if self.at_punct("{") {
                    let mut depth = 0usize;
                    while let Some(token) = self.peek() {
                        match &token.kind {
                            TokenKind::Punctuation(p) if p == "{" => {
                                depth += 1;
                                self.bump();
                            }
                            TokenKind::Punctuation(p) if p == "}" => {
                                depth -= 1;
                                self.bump();
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {
                                self.bump();
                            }
                        }
                    }
                }
                self.eat_punct(";");
                return None;
            }
            if self.at_keyword("import")
                || (self.peek_word_is("define") && !self.peek_second_is_punct("<"))
                || self.at_punct("#")
            {
                self.error_here(
                    "E0113",
                    "an annotation cannot be attached to this member kind (clause 35.3)",
                );
                self.recover_to_member_boundary();
                return None;
            }
            let mut members = self.parse_member()?;
            for member in &mut members {
                member.attach_annotations(&annotations);
            }
            return Some(members);
        }
        // `package` / `protected` / `private` visibility prefix of a
        // member (`package items: …`, `private mset: …`, clause 22) —
        // recorded on the field, not enforced. The prefix is consumed by
        // the field parser one level down.
        if (self.peek_word_is("package")
            || self.peek_word_is("protected")
            || self.peek_word_is("private"))
            && !matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
        {
            let word = match self.peek_kind() {
                Some(TokenKind::Keyword(word)) | Some(TokenKind::Identifier(word)) => word.clone(),
                _ => unreachable!("peek_word_is matched"),
            };
            self.bump();
            self.member_visibility = Some(word);
            let members = self.parse_member();
            self.member_visibility = None;
            return members;
        }
        // The contextual `static` member prefix (clause 6.9.3 fields,
        // 17.2.2 methods, 11.1.4.1 events, 11.2 `on` blocks): `static`
        // followed by a member declarator prefixes that member —
        // `static x: uint;`, `static const n: int = 0;`, `static !l:
        // string = "x";`, `static f() is { ... };`, `static event e;`,
        // `static on e { ... };`. A field or method genuinely named
        // `static` (`static: uint;`, `static() is { … }`, the name group
        // `static, x: uint;`) keeps its existing handling: the prefix
        // trigger requires a prefix token or a following name.
        if self.peek_word_is("static") && self.peek_second_starts_member_declarator() {
            self.bump(); // 'static'
            return self.parse_static_prefixed_member();
        }
        match self.peek_kind() {
            Some(TokenKind::Keyword(k)) if k == "import" => self.parse_import(),
            Some(TokenKind::Keyword(k)) if k == "define" => self.parse_define().map(|m| vec![m]),
            Some(TokenKind::Identifier(_)) => {
                if let Some(kind) = self.peek_tlm_kind() {
                    self.error_here(
                        "E0744",
                        &format!(
                            "'{kind}' is not supported: TLM ports and sockets are excluded \
                             from this implementation"
                        ),
                    );
                    self.recover_to_member_boundary();
                    None
                } else if matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
                {
                    self.parse_method().map(|m| vec![m])
                } else if self.peek_is_port_declaration() {
                    self.parse_port().map(|p| vec![p])
                } else {
                    self.parse_fields()
                }
            }
            Some(TokenKind::Keyword(k)) if k == "keep" => {
                self.parse_keep().map(|c| vec![Member::Constraint(c)])
            }
            Some(TokenKind::Keyword(k)) if k == "when" => self.parse_when(),
            Some(TokenKind::Keyword(k)) if k == "event" => self.parse_event().map(|e| vec![e]),
            Some(TokenKind::Keyword(k)) if k == "on" => {
                self.parse_on().map(|o| vec![Member::On(o)])
            }
            Some(TokenKind::Keyword(k)) if k == "cover" => {
                self.parse_cover_group().map(|c| vec![Member::Cover(c)])
            }
            Some(TokenKind::Keyword(k)) if k == "expect" || k == "assume" => {
                self.parse_expect().map(|e| vec![Member::Expect(e)])
            }
            Some(TokenKind::Punctuation(p)) if p == "#" => self.parse_hash_members(),
            // Clause 4.3.3: a bare `{ ... }` group of struct members is
            // pure syntax — no scope, no semantics. Its members splice
            // into the enclosing member list, in source order. Groups
            // nest: the inner `parse_member_list` reaches this arm again
            // for an inner group. The e convention writes the closing
            // brace as `};`, so a trailing `;` is accepted but optional.
            Some(TokenKind::Punctuation(p)) if p == "{" => {
                self.bump(); // '{' opens the group
                let group = self.parse_member_list();
                self.eat_punct(";");
                Some(group)
            }
            // The explicit `method name() …` spelling; the bare
            // `name() …` init style is handled by the identifier arm.
            Some(TokenKind::Keyword(k)) if k == "method" => self.parse_method().map(|m| vec![m]),
            // A keyword-spelled method name (`set(index: uint, …)` —
            // `set` is a Table 8 keyword). The `(` disambiguates from
            // the statement/member keywords handled above.
            Some(TokenKind::Keyword(_)) if matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(") => {
                self.parse_method().map(|m| vec![m])
            }
            // A keyword-spelled field name (`item: <type>;`, `prev:
            // llist_node of <type>;` — Table 8 keywords). The `:` or
            // dimension bracket disambiguates.
            Some(TokenKind::Keyword(_))
                if matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == ":")
                    || self.peek_second_is_word("is") =>
            {
                self.parse_fields()
            }
            // `%name` physical, `!name` do-not-generate and `~name`
            // range-generated field prefixes (clause 6.9.1/6.9.7). `!~`
            // lexes as one string-match operator token, but in member
            // position it can only be the two field prefixes read
            // together (rejected by `check.rs`, E0213).
            Some(TokenKind::Punctuation(p)) if p == "%" || p == "!" || p == "~" || p == "!~" => {
                self.parse_fields()
            }
            _ => {
                self.error_here(
                    "E0113",
                    "expected a field, method, 'when' or 'keep' declaration (other members are not supported yet)",
                );
                self.recover_to_member_boundary();
                None
            }
        }
    }

    /// `import a, b.c;` — records the imported module names; cross-file
    /// resolution is a later milestone.
    fn parse_import(&mut self) -> Option<Vec<Member>> {
        let start = self.current_span().0;
        self.bump(); // 'import'
        let mut names = Vec::new();
        loop {
            let (name, _) =
                self.expect_identifier("E0102", "expected a module name after 'import'")?;
            names.push(name);
            if !self.eat_punct(",") {
                break;
            }
        }
        self.expect_punct(";", "E0105", "expected ';' after the import list")?;
        let end = self.last_end();
        Some(vec![Member::Import {
            names,
            span: (start, end),
        }])
    }

    /// `define name value;` — a compile-time constant.
    fn parse_define(&mut self) -> Option<Member> {
        let start = self.current_span().0;
        self.bump(); // 'define'
        let (name, _name_span) =
            self.expect_identifier("E0102", "expected a name after 'define'")?;
        let value = if self.at_punct(";") {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.expect_punct(";", "E0105", "expected ';' after the define value")?;
        let end = self.last_end();
        Some(Member::Define {
            name,
            value,
            span: (start, end),
        })
    }

    /// `define <name['category]> "match expression" as [computed] { body };`
    /// — a macro definition (clause 15.2/15.3), recorded uninterpreted:
    /// the match-expression grammar (clause 15.4) and the expansion
    /// engine are later milestones.
    fn parse_macro_definition(&mut self) -> Option<Member> {
        let start = self.current_span().0;
        self.bump(); // 'define'
        self.expect_punct("<", "E0106", "expected '<' to open the macro name")?;
        let (name, name_span) = self.expect_identifier("E0102", "expected the macro name")?;
        let category = if self.eat_punct("'") {
            let (category, _) =
                self.expect_identifier("E0102", "expected the macro category after \"'\"")?;
            Some(category)
        } else {
            None
        };
        self.expect_punct(">", "E0107", "expected '>' to close the macro name")?;
        let pattern = match self.peek_kind() {
            Some(TokenKind::StringLiteral(text)) => {
                let text = text.clone();
                self.bump();
                text
            }
            _ => {
                self.error_here("E0118", "expected the match expression string");
                return None;
            }
        };
        self.expect_keyword_word("as")?;
        // `computed` is not a reserved word in the lexer's keyword table.
        let computed = self.eat_word("computed");
        self.expect_punct("{", "E0106", "expected '{' to open the macro body")?;
        let body = self.capture_braced_body();
        self.eat_punct(";");
        let end = self.last_end();
        Some(Member::Macro(crate::ast::MacroDecl {
            name,
            name_span,
            category,
            pattern,
            computed,
            annotations: Vec::new(),
            body,
            span: (start, end),
        }))
    }

    /// Whether the token after the current one is the given punctuation.
    fn peek_second_is_punct(&self, symbol: &str) -> bool {
        matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == symbol)
    }

    /// Whether the token after the current one is the given keyword.
    fn peek_second_is_keyword(&self, word: &str) -> bool {
        matches!(self.peek_second_kind(), Some(TokenKind::Keyword(w)) if w == word)
    }

    /// Whether the token after the current one is the given word, as a
    /// keyword or an identifier.
    fn peek_second_is_word(&self, word: &str) -> bool {
        matches!(
            self.peek_second_kind(),
            Some(TokenKind::Identifier(w)) if w == word
        ) || matches!(
            self.peek_second_kind(),
            Some(TokenKind::Keyword(w)) if w == word
        )
    }

    /// Whether the token after the current one can start the declarator
    /// of a `static`-prefixed member: the `const` prefix, the `event` /
    /// `on` / `method` member keywords, one of the `!` / `~` / `%` field
    /// prefixes, or the member name itself. A following `:`, `,`, `(` or
    /// `is` leaves the member to the regular field/method paths (a
    /// member genuinely named `static`).
    fn peek_second_starts_member_declarator(&self) -> bool {
        matches!(
            self.peek_second_kind(),
            Some(TokenKind::Punctuation(p)) if p == "!" || p == "~" || p == "%"
        ) || matches!(self.peek_second_kind(), Some(TokenKind::Identifier(_)))
            || matches!(
                self.peek_second_kind(),
                Some(TokenKind::Keyword(k))
                    if k == "const" || k == "event" || k == "on" || k == "method"
            )
    }

    /// The member after a consumed contextual `static` prefix (called
    /// with the cursor at the declarator). The member kind follows the
    /// declarator: `on`/`event`/`method` keywords keep their member
    /// parsers (now static-flagged), an identifier followed by `(` is a
    /// static method, and everything else is a field declaration (the
    /// `const`/`!`/`~`/`%` prefixes included).
    fn parse_static_prefixed_member(&mut self) -> Option<Vec<Member>> {
        self.member_static = true;
        let members = if self.at_keyword("on") {
            self.parse_on().map(|o| vec![Member::On(o)])
        } else if self.at_keyword("event") {
            self.parse_event().map(|e| vec![e])
        } else if self.at_keyword("method") {
            self.parse_method().map(|m| vec![m])
        } else if matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
            && self.at_identifier()
        {
            self.parse_method().map(|m| vec![m])
        } else if self.at_identifier()
            || self.at_keyword("const")
            || matches!(self.peek_kind(), Some(TokenKind::Punctuation(p)) if p == "!" || p == "~" || p == "%" || p == "!~")
        {
            self.parse_fields()
        } else {
            self.error_here(
                "E0104",
                "expected a field, method, event or 'on' declaration after 'static'",
            );
            self.member_static = false;
            self.recover_to_member_boundary();
            return None;
        };
        self.member_static = false;
        members
    }

    /// Collect the raw tokens up to and including the `}` matching the
    /// already-consumed `{`. Macro bodies are recorded, never parsed —
    /// a simple macro's template may contain constructs the parser does
    /// not know (the macro teaches the parser about them).
    fn capture_braced_body(&mut self) -> Vec<Token> {
        let mut captured = Vec::new();
        let mut depth = 1usize;
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == "{" => {
                    depth += 1;
                    captured.push(self.bump());
                }
                TokenKind::Punctuation(p) if p == "}" => {
                    let token = self.bump();
                    depth -= 1;
                    if depth == 0 {
                        return captured;
                    }
                    captured.push(token);
                }
                _ => captured.push(self.bump()),
            }
        }
        self.error_here("E0107", "expected '}' to close the macro body");
        captured
    }

    /// `cover <event> is { [items, crosses, transitions, option
    /// entries] };` (clause 14.2) or `cover <event> is empty;`. Items
    /// parse structurally (`item name [: type] [= expr] [using …];`);
    /// header/body options retain raw tokens with source spans. The
    /// coverage model validates supported option expressions and scopes;
    /// runtime collection belongs to the interpreter.
    fn parse_cover_group(&mut self) -> Option<crate::ast::CoverGroupDecl> {
        let start = self.current_span().0;
        self.bump(); // 'cover'
        let event = self.parse_expr()?;
        // The group identifies by its sampling event's path.
        let name = render_expr_path(&event).unwrap_or_default();
        let name_span = event.span();
        let mut options = Vec::new();
        if self.eat_keyword("using") {
            let mut entry = Vec::new();
            let mut depth = 0usize;
            while self.peek().is_some() {
                if depth == 0
                    && self.peek_word_is("is")
                    && match self.peek_second_kind() {
                        Some(TokenKind::Punctuation(p)) => p == "{",
                        Some(TokenKind::Keyword(k)) => k == "also" || k == "empty",
                        _ => false,
                    }
                {
                    break;
                }
                let token = self.bump();
                if let TokenKind::Punctuation(p) = &token.kind {
                    match p.as_str() {
                        "(" | "[" | "{" => depth += 1,
                        ")" | "]" | "}" => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
                entry.push(token);
            }
            options.push(entry);
        }
        self.expect_keyword_word("is")?;
        // `cover ... is also { .. }` extends the group (clause 14.6).
        let is_also = self.eat_keyword("also");
        if self.eat_keyword("empty") {
            self.expect_stmt_semi("expected ';' after the cover group")?;
            let end = self.last_end();
            return Some(crate::ast::CoverGroupDecl {
                name,
                name_span,
                event,
                empty: true,
                is_also,
                items: Vec::new(),
                annotations: Vec::new(),
                options,
                span: (start, end),
            });
        }
        self.expect_punct("{", "E0106", "expected '{' to open the cover group body")?;
        let mut items = Vec::new();
        while !self.at_punct("}") && self.peek().is_some() {
            if self.at_punct(";") {
                // A stray empty statement (`;;`) is tolerated.
                self.bump();
                continue;
            }
            if self.at_keyword("item") || self.at_keyword("cross") || self.at_keyword("transition")
            {
                let item_start = self.peek().expect("coverage item token exists").start;
                let kind = if self.at_keyword("item") {
                    crate::ast::CoverItemKind::Item
                } else if self.at_keyword("cross") {
                    crate::ast::CoverItemKind::Cross
                } else {
                    crate::ast::CoverItemKind::Transition
                };
                self.bump(); // kind keyword
                let mut names = Vec::new();
                loop {
                    let (name, name_span) =
                        self.expect_word("E0102", "expected the cover item name")?;
                    names.push((name, name_span));
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                let mut ty = None;
                let mut expr = None;
                if kind == crate::ast::CoverItemKind::Item && self.eat_punct(":") {
                    ty = Some(self.parse_type()?);
                    if self.eat_punct("=") {
                        expr = Some(self.parse_expr()?);
                    }
                }
                // The `using ...` option clause runs to the statement's
                // `;` and is recorded verbatim; braced option blocks
                // (`ranges = { range(...); range(...); }`) are skipped
                // with depth counting so inner semicolons do not end the
                // clause.
                let mut using = Vec::new();
                if self.eat_keyword("using") {
                    let mut depth = 0usize;
                    while let Some(token) = self.peek() {
                        match &token.kind {
                            TokenKind::Punctuation(p) if p == ";" && depth == 0 => break,
                            TokenKind::Punctuation(p) if p == "{" => {
                                depth += 1;
                                using.push(self.bump());
                            }
                            TokenKind::Punctuation(p) if p == "}" => {
                                depth = depth.saturating_sub(1);
                                using.push(self.bump());
                            }
                            _ => using.push(self.bump()),
                        }
                    }
                }
                self.expect_stmt_semi("expected ';' after the cover item")?;
                let end = self.last_end();
                items.push(crate::ast::CoverItemDecl {
                    kind,
                    names,
                    ty,
                    expr,
                    using,
                    span: (item_start, end),
                });
            } else {
                // A group-level option entry (`per_instance = TRUE;`,
                // `weight = ...;`) — recorded verbatim, not interpreted.
                let mut entry = Vec::new();
                while let Some(token) = self.peek() {
                    if matches!(&token.kind, TokenKind::Punctuation(p) if p == ";") {
                        break;
                    }
                    if matches!(&token.kind, TokenKind::Punctuation(p) if p == "}") {
                        break;
                    }
                    entry.push(self.bump());
                }
                self.eat_punct(";");
                if entry.is_empty() {
                    // No progress — skip a token to avoid looping.
                    if self.peek().is_some() && !self.at_punct("}") {
                        self.bump();
                    } else {
                        break;
                    }
                }
                options.push(entry);
            }
        }
        self.expect_punct("}", "E0107", "expected '}' to close the cover group body")?;
        self.expect_stmt_semi("expected ';' after the cover group")?;
        let end = self.last_end();
        Some(crate::ast::CoverGroupDecl {
            name,
            name_span,
            event,
            empty: false,
            is_also,
            items,
            annotations: Vec::new(),
            options,
            span: (start, end),
        })
    }

    /// `expect <temporal-expression> [else <failure body>];` and the
    /// `assume` twin (clause 11.4). The temporal expression parses into
    /// the clause 12 grammar; evaluation over paths is the temporal
    /// engine, a later milestone. The failure body parses as ordinary
    /// actions.
    fn parse_expect(&mut self) -> Option<crate::ast::ExpectDecl> {
        let start = self.current_span().0;
        let kind = match self.peek_kind() {
            Some(TokenKind::Keyword(k)) if k == "expect" => crate::ast::ExpectKind::Expect,
            _ => crate::ast::ExpectKind::Assume,
        };
        self.bump(); // 'expect' / 'assume'
        let te = self.parse_temporal_expr()?;
        let mut else_body = Vec::new();
        // The one-statement else form consumes its own terminator; the
        // member-level `;` then only applies to the braced/no-else
        // forms.
        let mut semi_consumed_by_else = false;
        if self.eat_keyword("else") {
            if self.eat_punct("{") {
                else_body = self.parse_statements();
                self.expect_punct("}", "E0107", "expected '}' to close the 'else' body")?;
            } else if let Some(statement) = self.parse_statement() {
                else_body.push(statement);
                semi_consumed_by_else = true;
            }
        }
        if !semi_consumed_by_else {
            self.expect_stmt_semi("expected ';' after the expect member")?;
        }
        let end = self.last_end();
        Some(crate::ast::ExpectDecl {
            kind,
            te,
            else_body,
            annotations: Vec::new(),
            span: (start, end),
        })
    }

    /// The clause 12 temporal-expression grammar. Precedence, loosest to
    /// tightest: `=>` (12.2.14), `or` (12.2.8), `and` (12.2.7), the
    /// binary sampling `@` (12.2.6), repeats and prefix operators, then
    /// the atoms — Table 37 is an image in the local copy, so this order
    /// follows the prose conventions (`or` looser than `and`, sampling
    /// binds over both, yield loosest as the expect shape requires).
    fn parse_temporal_expr(&mut self) -> Option<crate::ast::TemporalExpr> {
        let lhs = self.parse_te_or()?;
        if self.at_punct("=>") {
            self.bump();
            let rhs = self.parse_temporal_expr()?;
            return Some(crate::ast::TemporalExpr::Yield {
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            });
        }
        Some(lhs)
    }

    fn parse_te_or(&mut self) -> Option<crate::ast::TemporalExpr> {
        let mut lhs = self.parse_te_and()?;
        while self.eat_keyword("or") {
            let rhs = self.parse_te_and()?;
            lhs = crate::ast::TemporalExpr::Or(Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    fn parse_te_and(&mut self) -> Option<crate::ast::TemporalExpr> {
        let mut lhs = self.parse_te_sample()?;
        while self.eat_keyword("and") {
            let rhs = self.parse_te_sample()?;
            lhs = crate::ast::TemporalExpr::And(Box::new(lhs), Box::new(rhs));
        }
        Some(lhs)
    }

    /// The suffix sampling operator: `te @event` (12.2.6) — the operand
    /// is a bare dotted event path (`@clk`-style atoms are the unary
    /// operator, 12.2.5).
    fn parse_te_sample(&mut self) -> Option<crate::ast::TemporalExpr> {
        let mut te = self.parse_te_prefix()?;
        while self.at_punct("@") {
            self.bump();
            let event = self.parse_te_event_path()?;
            te = crate::ast::TemporalExpr::Sampled {
                te: Box::new(te),
                event: Box::new(event),
            };
        }
        // `te exec { actions }` runs the actions on each success of `te`.
        while self.eat_keyword("exec") {
            self.expect_punct("{", "E0106", "expected '{' to open the 'exec' block")?;
            let body = self.parse_statements();
            self.expect_punct("}", "E0107", "expected '}' to close the 'exec' block")?;
            te = crate::ast::TemporalExpr::Exec {
                te: Box::new(te),
                body,
            };
        }
        Some(te)
    }

    /// Repeats and the prefix operators `not`, `fail`, `eventually`.
    /// Three repeat spellings (12.2.10–12.2.12): the fixed repeat
    /// `[n]*te` (a single bound, no `..`), the true-match repeat
    /// `~[l..h]*te` (`~`; a single bound is the exact count) and the
    /// first-match repeat `[l..h]*te` (a range without `~`, valid only
    /// as a sequence item).
    fn parse_te_prefix(&mut self) -> Option<crate::ast::TemporalExpr> {
        if self.eat_keyword("not") {
            let inner = self.parse_te_prefix()?;
            return Some(crate::ast::TemporalExpr::Not(Box::new(inner)));
        }
        if self.eat_keyword("fail") {
            let inner = self.parse_te_prefix()?;
            return Some(crate::ast::TemporalExpr::Fail(Box::new(inner)));
        }
        if self.eat_keyword("eventually") {
            let inner = self.parse_te_prefix()?;
            return Some(crate::ast::TemporalExpr::Eventually(Box::new(inner)));
        }
        let true_match = self.at_punct("~");
        let bracket_repeat = (self.at_punct("[") && !true_match)
            || (true_match && {
                let second = self.peek_second_kind();
                matches!(second, Some(TokenKind::Punctuation(p)) if p == "[")
            });
        if bracket_repeat {
            if true_match {
                self.bump(); // '~'
            }
            self.bump(); // '['
            // `~[..]*te` / `[..]*te` — an empty low bound is the
            // unbounded form (12.2.11, 12.2.12).
            let low = if self.at_punct("..") {
                None
            } else {
                Some(self.parse_expr()?)
            };
            let ranged = self.eat_punct("..");
            let high = if ranged {
                if self.at_punct("]") {
                    None
                } else {
                    Some(self.parse_expr()?)
                }
            } else {
                None
            };
            // A range without `~` is the first-match repeat (12.2.12);
            // a single bound is the fixed repeat (12.2.10) — or, under
            // `~`, the exact-count form of the true-match repeat
            // (12.2.11).
            let kind = match (true_match, ranged) {
                (true, _) => crate::ast::RepeatKind::TrueMatch,
                (false, true) => crate::ast::RepeatKind::FirstMatch,
                (false, false) => crate::ast::RepeatKind::Fixed,
            };
            let high = match (true_match, ranged, &low) {
                // `~[n]*te` is n consecutive successes: n..n.
                (true, false, Some(expr)) => Some(expr.clone()),
                _ => high,
            };
            self.expect_punct("]", "E0107", "expected ']' to close the repeat range")?;
            self.expect_punct("*", "E0106", "expected '*' after the repeat range")?;
            let te = self.parse_te_prefix()?;
            return Some(crate::ast::TemporalExpr::Repeat {
                kind,
                low,
                high,
                te: Box::new(te),
            });
        }
        self.parse_te_atom()
    }

    /// The temporal atoms: `cycle`, `true(exp)`, `change/rise/fall(exp)`,
    /// `@event`, `{ sequences }`, `( te )` (12.2.3–12.2.5, 12.2.9,
    /// 12.2.18).
    fn parse_te_atom(&mut self) -> Option<crate::ast::TemporalExpr> {
        if self.eat_keyword("cycle") {
            return Some(crate::ast::TemporalExpr::Cycle);
        }
        for (routine, edge) in [
            ("true", None::<crate::ast::EdgeRoutine>),
            ("change", Some(crate::ast::EdgeRoutine::Change)),
            ("rise", Some(crate::ast::EdgeRoutine::Rise)),
            ("fall", Some(crate::ast::EdgeRoutine::Fall)),
        ] {
            if self.peek_word_is(routine)
                && matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
            {
                self.bump();
                self.expect_punct("(", "E0109", "expected '(' after the temporal routine")?;
                let expr = self.parse_expr()?;
                self.expect_punct(")", "E0110", "expected ')' after the sampled expression")?;
                return match edge {
                    None => Some(crate::ast::TemporalExpr::True { expr }),
                    Some(routine) => Some(crate::ast::TemporalExpr::EdgeSample { routine, expr }),
                };
            }
        }
        if self.at_punct("@") {
            self.bump();
            return self.parse_te_event_path();
        }
        if self.eat_punct("{") {
            let mut items = vec![self.parse_temporal_expr()?];
            while self.eat_punct(";") {
                if self.at_punct("}") {
                    break;
                }
                items.push(self.parse_temporal_expr()?);
            }
            self.expect_punct("}", "E0107", "expected '}' to close the temporal sequence")?;
            return Some(crate::ast::TemporalExpr::Sequence { items });
        }
        if self.eat_punct("(") {
            let inner = self.parse_temporal_expr()?;
            self.expect_punct(
                ")",
                "E0110",
                "expected ')' to close the temporal expression",
            )?;
            return Some(crate::ast::TemporalExpr::Group(Box::new(inner)));
        }
        // `detach(te)`: the operand runs as its own attempt stream.
        if self.eat_keyword("detach") {
            self.expect_punct("(", "E0109", "expected '(' after 'detach'")?;
            let inner = self.parse_temporal_expr()?;
            self.expect_punct(
                ")",
                "E0110",
                "expected ')' to close the detached temporal expression",
            )?;
            return Some(crate::ast::TemporalExpr::Detach(Box::new(inner)));
        }
        // `delay(exp)` counts simulation time; the run loop's time unit is
        // one virtual cycle.
        if self.eat_keyword("delay") {
            self.expect_punct("(", "E0109", "expected '(' after 'delay'")?;
            let expr = self.parse_expr()?;
            self.expect_punct(")", "E0110", "expected ')' after the delay expression")?;
            return Some(crate::ast::TemporalExpr::Repeat {
                kind: crate::ast::RepeatKind::Delay,
                low: Some(expr),
                high: None,
                te: Box::new(crate::ast::TemporalExpr::Cycle),
            });
        }
        self.error_here(
            "E0120",
            "unsupported or unexpected temporal-expression construct",
        );
        None
    }

    /// `@`-event path: dotted words, each optionally `$`-suffixed
    /// (`@sys.cpuclk`, `@driver.p$`).
    fn parse_te_event_path(&mut self) -> Option<crate::ast::TemporalExpr> {
        let (start, _) = self.current_span();
        let (first, _) = self.expect_word("E0102", "expected the event name after '@'")?;
        let mut first = first;
        if self.eat_punct("::") {
            let (event, _) =
                self.expect_word("E0102", "expected a static event name after '::'")?;
            first.push_str("::");
            first.push_str(&event);
        }
        while self.at_punct("$") {
            self.bump();
            first.push('$');
        }
        // `Type::field[i].event` reads the list from the static field.
        let mut target = match first.split_once("::") {
            Some((type_name, member)) => Expr::StaticAccess {
                type_name: type_name.to_owned(),
                member: member.to_owned(),
                member_span: (start, self.last_end()),
                span: (start, self.last_end()),
            },
            None => Expr::Ident {
                name: first.clone(),
                span: (start, self.last_end()),
            },
        };
        let mut path = vec![first];
        let mut indexed = false;
        loop {
            if self.eat_punct("[") {
                let index = self.parse_expr()?;
                self.expect_punct("]", "E0111", "expected ']' after the event receiver index")?;
                target = Expr::Index {
                    base: Box::new(target),
                    index: Box::new(index),
                    span: (start, self.last_end()),
                };
                indexed = true;
            } else if self.eat_punct(".") {
                let (mut name, name_span) =
                    self.expect_word("E0102", "expected a path segment after '.'")?;
                while self.eat_punct("$") {
                    name.push('$');
                }
                path.push(name.clone());
                target = Expr::MemberAccess {
                    object: Box::new(target),
                    name,
                    name_span,
                    span: (start, self.last_end()),
                };
            } else {
                break;
            }
        }
        if indexed {
            if !matches!(target, Expr::MemberAccess { .. }) {
                self.error_here("E0102", "expected an event name after the indexed receiver");
                return None;
            }
            Some(crate::ast::TemporalExpr::IndexedEventRef { target })
        } else {
            Some(crate::ast::TemporalExpr::EventRef { path })
        }
    }

    /// `on <event-path> { statements };` — an `on` struct member (clause
    /// 11.2). The event is a dotted path; the actions run when the event
    /// fires. Extending is a repeated declaration, so one `Member::On`
    /// per source block; composition keeps them in order. The clause's
    /// no-time-consuming-actions restriction is not enforced.
    fn parse_on(&mut self) -> Option<OnDecl> {
        let start = self.current_span().0;
        self.bump(); // 'on'
        let (segment, _) = self.expect_identifier("E0102", "expected an event name after 'on'")?;
        // `on Type::event { ... }` — the type-qualified form (clause
        // 11.2) naming a static event of another struct; the block is
        // static context (no `me`), like the `static on` form.
        let (type_qualified, path) = if self.at_punct("::") {
            self.bump();
            let (event, _) =
                self.expect_identifier("E0102", "expected an event name after '::'")?;
            (Some(segment), vec![event])
        } else {
            let mut path = vec![segment];
            while self.eat_punct(".") {
                let (segment, _) =
                    self.expect_identifier("E0102", "expected a path segment after '.'")?;
                path.push(segment);
            }
            (None, path)
        };
        self.expect_punct("{", "E0106", "expected '{' to open the 'on' body")?;
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the 'on' body")?;
        self.eat_punct(";");
        let end = self.last_end();
        Some(OnDecl {
            path,
            is_static: self.member_static,
            type_qualified,
            annotations: Vec::new(),
            body,
            span: (start, end),
        })
    }

    /// One `#define` / `#undef` / `#ifdef` / `#ifndef` preprocessor
    /// directive in member position (clause 21.3).
    fn parse_hash_members(&mut self) -> Option<Vec<Member>> {
        match self.parse_hash_directive(true)? {
            HashBody::Members(members) => Some(members),
            HashBody::Skipped => Some(Vec::new()),
            HashBody::Statements(_) => unreachable!("member position returns members"),
        }
    }

    /// The statement-position twin of [`Self::parse_hash_members`],
    /// called from the statement loop.
    fn parse_hash_statements(&mut self) -> Option<Vec<Stmt>> {
        match self.parse_hash_directive(false)? {
            HashBody::Statements(statements) => Some(statements),
            HashBody::Skipped => Some(Vec::new()),
            HashBody::Members(_) => unreachable!("statement position returns statements"),
        }
    }

    /// Consume one `#` directive. `#define NAME <replacement>;` records
    /// the flag; the replacement-rule half of clause 21.3 has already
    /// been applied by the token pre-pass in [`crate::preproc`], which
    /// substitutes defined names before the parser runs. An
    /// `#ifdef`/`#ifndef` body is parsed only when included; excluded
    /// code is skipped without parsing ("ignore it", clause 21.3). The
    /// optional `#else` (21.3: "an alternative statement when the
    /// condition does not hold") flips the sides — its group parses
    /// when the first was skipped and is skipped when the first
    /// parsed. The body grammar follows the position: members in a
    /// struct body, statements in an action block.
    fn parse_hash_directive(&mut self, member_position: bool) -> Option<HashBody> {
        self.bump(); // '#'
        let directive = match self.peek_kind() {
            Some(TokenKind::Identifier(word))
                if word == "ifdef" || word == "ifndef" || word == "undef" =>
            {
                word.clone()
            }
            Some(TokenKind::Keyword(word)) if word == "define" => word.clone(),
            _ => {
                self.error_here(
                    "E0117",
                    "expected '#ifdef', '#ifndef', '#define' or '#undef'",
                );
                self.recover_to_member_boundary();
                return None;
            }
        };
        self.bump(); // directive word
        let (name, name_span) =
            self.expect_identifier("E0102", "expected a name after the directive")?;
        match directive.as_str() {
            "define" => {
                self.consume_hash_replacement(name_span.1.line);
                self.defined.insert(name);
                Some(HashBody::Skipped)
            }
            "undef" => {
                // `#undef NAME;` or the bare flag form terminated by the
                // line end, mirroring `#define`.
                if self
                    .peek()
                    .is_some_and(|t| t.start.line == name_span.1.line)
                {
                    self.expect_punct(";", "E0105", "expected ';' after '#undef'")?;
                }
                self.defined.remove(&name);
                Some(HashBody::Skipped)
            }
            _ => {
                let included = if directive == "ifdef" {
                    self.defined.contains(&name)
                } else {
                    !self.defined.contains(&name)
                };
                self.expect_punct("{", "E0106", "expected '{' to open the directive body")?;
                // 21.3 puts the primary code "inside the (first)
                // braces"; the `#else` group follows the first `}`,
                // either directly (`} #else { .. };`) or after the
                // group's `;` (`}; #else { .. };`). The extractable
                // prose does not fix the terminator's position (the
                // syntax example is an image in the local redline copy),
                // so both spellings are accepted here and in the
                // pre-pass.
                if included {
                    let body = self.parse_hash_group(member_position)?;
                    self.eat_punct(";");
                    if self.at_hash_else() {
                        self.skip_hash_else_group()?;
                    }
                    return Some(body);
                }
                self.skip_balanced_braces();
                self.eat_punct(";");
                if self.at_hash_else() {
                    // The alternative group is the included one now.
                    self.bump(); // '#'
                    self.bump(); // 'else'
                    self.expect_punct("{", "E0106", "expected '{' to open the '#else' body")?;
                    let body = self.parse_hash_group(member_position)?;
                    self.eat_punct(";");
                    return Some(body);
                }
                Some(HashBody::Skipped)
            }
        }
    }

    /// Parse one included directive group's body and consume the
    /// closing `}`. Members in a struct body, statements in an action
    /// block (21.3's position rule). The trailing `;` is the caller's.
    fn parse_hash_group(&mut self, member_position: bool) -> Option<HashBody> {
        if member_position {
            // parse_member_list consumes the closing `}`; the e
            // convention writes `};`.
            Some(HashBody::Members(self.parse_member_list()))
        } else {
            let body = self.parse_statements();
            self.expect_punct("}", "E0107", "expected '}' to close the directive body")?;
            Some(HashBody::Statements(body))
        }
    }

    /// Whether an `#else` directive starts here. `else` lexes as a
    /// keyword (unlike the other directive words); the identifier form
    /// is tolerated for symmetry with the pre-pass.
    fn at_hash_else(&self) -> bool {
        matches!(
            (self.peek_kind(), self.peek_second_kind()),
            (
                Some(TokenKind::Punctuation(p)),
                Some(TokenKind::Keyword(k) | TokenKind::Identifier(k))
            ) if p == "#" && k == "else"
        )
    }

    /// Consume an `#else` group that is excluded (the first branch was
    /// included): the `#else` header, its brace group (skipped without
    /// parsing, 21.3) and the group's `;`.
    fn skip_hash_else_group(&mut self) -> Option<()> {
        self.bump(); // '#'
        self.bump(); // 'else'
        self.expect_punct("{", "E0106", "expected '{' to open the '#else' body")?;
        self.skip_balanced_braces();
        self.eat_punct(";");
        Some(())
    }

    /// Consume the `#define` replacement text without recording it —
    /// the clause 21.3 replacement rules are applied by the token
    /// pre-pass in [`crate::preproc`]; this consumption keeps the
    /// directive's replacement line out of the parsed stream. A
    /// replacement ends at `;` or at the end of the name's line —
    /// clause 21.3 allows line breaks in a replacement only behind a
    /// backslash, which the lexer does not produce.
    fn consume_hash_replacement(&mut self, name_line: usize) {
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == ";" => {
                    self.bump();
                    return;
                }
                _ if token.start.line > name_line => return,
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Skip tokens after a directive's `{` with brace-depth counting, up
    /// to and including the matching `}`. Skipped code is ignored, not
    /// parsed (clause 21.3).
    fn skip_balanced_braces(&mut self) {
        let mut depth = 1usize;
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == "{" => {
                    depth += 1;
                    self.bump();
                }
                TokenKind::Punctuation(p) if p == "}" => {
                    self.bump();
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// `when <modifier> [<modifier> ..] { members };` — a modifier is
    /// `value'id` or a bare `id` (the reference grammar's
    /// `struct_type_modifier`); the base-struct id, when present, is the
    /// last modifier.
    fn parse_when(&mut self) -> Option<Vec<Member>> {
        let start = self.current_span().0;
        self.bump(); // 'when'
        let mut modifiers = Vec::new();
        while self.at_identifier() {
            let (value, value_span) = self.take_identifier();
            // A missing identifier after `'` is recorded by
            // expect_identifier; keep parsing the when body with `id: None`.
            let id = if self.at_punct("'") {
                self.bump();
                self.expect_identifier(
                    "E0102",
                    "expected an identifier after \"'\" in the subtype modifier",
                )
            } else {
                None
            };
            modifiers.push(SubtypeModifier {
                value,
                value_span,
                id,
            });
        }
        if modifiers.is_empty() {
            self.error_here("E0102", "expected a subtype modifier after 'when'");
            self.recover_to_member_boundary();
            return None;
        }
        // The optional `is` before the body (6.7.1's `when v't is { .. }`).
        self.eat_keyword("is");
        if self
            .expect_punct("{", "E0106", "expected '{' to open the 'when' body")
            .is_none()
        {
            self.recover_to_member_boundary();
            return Some(vec![Member::When(WhenDecl {
                modifiers,
                members: Vec::new(),
                span: (start, self.last_end()),
            })]);
        }
        let members = self.parse_member_list();
        let end = self.last_end();
        // e convention writes the closing brace as `};`; the semicolon is
        // accepted but not required.
        self.eat_punct(";");
        Some(vec![Member::When(WhenDecl {
            modifiers,
            members,
            span: (start, end),
        })])
    }

    /// `name, name: type [= init];` — a name group declares one field per
    /// name, with the shared prefixes, type and init value (clause 6.9.1:
    /// `[package|protected|private] [static] [const] [!|~] [%] name[: type]
    /// [[lo..hi]] [((bits|bytes): n)] [= init-value]`; the contextual
    /// `static` prefix (clause 6.9.3) is consumed by `parse_member` and
    /// reaches the fields through `member_static`).
    fn parse_fields(&mut self) -> Option<Vec<Member>> {
        // `const` prefix (clause 6.9.4). The word is contextual, so it is
        // only a prefix when a prefix token or the name follows it — a
        // field genuinely named `const` (`const: uint;`, `const, x:
        // uint;`) keeps parsing as a name.
        let is_const = self.peek_word_is("const")
            && (self.peek_second_is_punct("!")
                || self.peek_second_is_punct("~")
                || self.peek_second_is_punct("%")
                || matches!(self.peek_second_kind(), Some(TokenKind::Identifier(_))));
        if is_const {
            self.bump();
        }
        // `!name` do-not-generate and `~name` range-generated (clause
        // 6.9.7) prefixes, in either written order; `%name` physical
        // after them (`!%` and `~%` are legal shapes, clause 6.9.1).
        // `!` with `~` parses and is rejected by `check.rs` (E0213).
        let mut no_gen = false;
        let mut range_gen = false;
        // `!~` lexes as one string-match operator token; in member
        // position it can only be the two field prefixes read together.
        if self.eat_punct("!~") {
            no_gen = true;
            range_gen = true;
        }
        loop {
            if !no_gen && self.eat_punct("!") {
                no_gen = true;
            } else if !range_gen && self.eat_punct("~") {
                range_gen = true;
            } else {
                break;
            }
        }
        let physical = self.eat_punct("%");
        let (first, first_span) = self.expect_word("E0102", "expected field name")?;
        let mut names = vec![(first, first_span)];
        while self.eat_punct(",") {
            let (name, name_span) = self.expect_word("E0102", "expected field name after ','")?;
            names.push((name, name_span));
        }
        // Optional fixed-size dimension: `regs[4] : list of byte;`. The
        // list-length constraint is not modeled yet, so the dimension is
        // accepted and dropped.
        if self.at_punct("[") {
            self.bump();
            self.parse_expr()?;
            self.expect_punct("]", "E0107", "expected ']' after the field dimension")?;
        }
        // `name is instance;` — an implicitly typed field whose type is
        // the same-named struct (`verify is instance;`).
        if self.at_keyword("is") && !self.at_punct(":") {
            self.bump(); // 'is'
            // `inline` is an ordinary word to the lexer, not a keyword.
            let is_instance = self.eat_keyword("instance");
            let is_inline = !is_instance && self.eat_word("inline");
            if !is_instance && !is_inline {
                self.error_here("E0104", "expected 'instance' or 'inline' after 'is'");
                return None;
            }
            if !self.eat_punct(";") && !self.at_punct("}") {
                self.expect_punct(";", "E0105", "expected ';' after field declaration")?;
            }
            let _end = self.last_end();
            return Some(
                names
                    .into_iter()
                    .map(|(name, name_span)| {
                        Member::Field(Field {
                            name: name.clone(),
                            name_span,
                            ty: TypeExpr::Named {
                                name,
                                span: name_span,
                            },
                            physical: false,
                            no_gen: false,
                            range_gen: false,
                            is_const: false,
                            is_static: self.member_static,
                            is_instance,
                            is_inline,
                            init: None,
                            visibility: self.member_visibility.clone(),
                            annotations: Vec::new(),
                        })
                    })
                    .collect(),
            );
        }
        self.expect_punct(":", "E0103", "expected ':' after field name")?;
        let ty = self.parse_type()?;
        // `= init-value` (clause 6.9.1/6.9.2): recorded as written and
        // applied to every name of the group. It must be a constant
        // expression; `check.rs` rejects an init value on a generated
        // field (E0211) and the interpreter applies it at instance
        // creation.
        let init = if self.eat_punct("=") {
            Some(self.parse_expr()?)
        } else {
            None
        };
        // `is instance` marks a unit instance (recorded for generation,
        // GEN-13); `is inline` (an ordinary word to the lexer) marks a
        // struct field that is generated like any other (GEN-17).
        let mut is_instance = false;
        let mut is_inline = false;
        if self.eat_keyword("is") {
            if self.eat_keyword("instance") {
                is_instance = true;
            } else if self.eat_word("inline") {
                is_inline = true;
            } else {
                self.error_here("E0104", "expected 'instance' or 'inline' after 'is'");
                return None;
            }
        }
        // The final member of a body may omit the `;` (Specman accepts
        // both spellings).
        if !self.eat_punct(";") && !self.at_punct("}") {
            self.expect_punct(";", "E0105", "expected ';' after field declaration")?;
        }
        Some(
            names
                .into_iter()
                .map(|(name, name_span)| {
                    Member::Field(Field {
                        name,
                        name_span,
                        ty: ty.clone(),
                        physical,
                        no_gen,
                        range_gen,
                        is_const,
                        is_static: self.member_static,
                        is_instance,
                        is_inline,
                        init: init.clone(),
                        visibility: self.member_visibility.clone(),
                        annotations: Vec::new(),
                    })
                })
                .collect(),
        )
    }

    /// `name(params): return_type is [also|first|only] { statements };`
    /// — or, after a consumed contextual `static` prefix, the static
    /// form `static name(params) ...` (clause 17.2.2): the flag comes
    /// from `member_static`. The static method's restrictions (`me`
    /// and the generation/check/message actions are not usable; not a
    /// TCM; extension only in the declaring struct) are the
    /// well-formedness pass's and elaboration's business.
    fn parse_method(&mut self) -> Option<Member> {
        let start = self.current_span().0;
        // Optional explicit `method` keyword (`method name() is { .. }`).
        self.eat_keyword("method");
        let (name, name_span) = self.expect_word("E0102", "expected the method name")?;
        self.expect_punct(
            "(",
            "E0109",
            "expected '(' to open the method parameter list",
        )?;
        let mut params = Vec::new();
        if !self.at_punct(")") {
            loop {
                let (param_name, param_span) =
                    self.expect_word("E0102", "expected parameter name")?;
                // `name: type` or the untyped `name` (clause 17), which
                // accepts anything.
                let ty = if self.eat_punct(":") {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push(Param {
                    name: param_name,
                    name_span: param_span,
                    ty,
                });
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        self.expect_punct(
            ")",
            "E0110",
            "expected ')' to close the method parameter list",
        )?;
        let return_type = if self.eat_punct(":") {
            Some(self.parse_type()?)
        } else {
            None
        };
        // TCM suffix: `name() @event [also|first|only] is { .. }` — the
        // event expression is stored as written (e.g. `@sys.any`,
        // `@driver.clock`).
        let tcm_event = if self.at_punct("@") {
            self.bump();
            Some(self.parse_expr()?)
        } else {
            None
        };
        // Clause 6.13: inside an interface body a method member is a
        // SIGNATURE — `name(params): ret-type;` with no body. It records
        // as a body-less method; the interpreter never runs it (dispatch
        // goes through the implementing struct's method, E0414 when
        // absent).
        if self.interface_body && (self.at_punct(";") || self.at_punct("}")) {
            self.eat_punct(";");
            let end = self.last_end();
            return Some(Member::Method(MethodDecl {
                name,
                name_span,
                params,
                return_type,
                tcm_event,
                modifier: None,
                is_static: false,
                annotations: Vec::new(),
                body: Vec::new(),
                span: (start, end),
            }));
        }
        if !self.eat_keyword("is") {
            self.error_here("E0115", "expected 'is' to start the method body");
            self.recover_to_member_boundary();
            return None;
        }
        let modifier = if self.eat_keyword("also") {
            Some(MethodModifier::Also)
        } else if self.eat_keyword("first") {
            Some(MethodModifier::First)
        } else if self.eat_keyword("only") {
            Some(MethodModifier::Only)
        } else {
            None
        };
        // `is empty;` — a body-less method (no-op by declaration).
        // `is undefined;` — declared unimplemented; the same body-less
        // shape (calling it is a later-milestone runtime distinction).
        if self.eat_keyword("empty") || self.eat_keyword("undefined") {
            self.expect_punct(";", "E0105", "expected ';' after the method declaration")?;
            let end = self.last_end();
            return Some(Member::Method(MethodDecl {
                name,
                name_span,
                params,
                return_type,
                tcm_event,
                modifier,
                is_static: self.member_static,
                annotations: Vec::new(),
                body: Vec::new(),
                span: (start, end),
            }));
        }
        self.expect_punct("{", "E0106", "expected '{' to open the method body")?;
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the method body")?;
        // The `;` may be omitted when the method is the last member of a
        // body (Specman accepts both spellings).
        if !self.eat_punct(";") && !self.at_punct("}") {
            self.expect_punct(";", "E0105", "expected ';' after the method declaration")?;
        }
        let end = self.last_end();
        Some(Member::Method(MethodDecl {
            name,
            name_span,
            params,
            return_type,
            tcm_event,
            modifier,
            is_static: self.member_static,
            annotations: Vec::new(),
            body,
            span: (start, end),
        }))
    }

    /// `name: <dir> simple_port of <type> is instance;` — the direction
    /// spellings are identifiers in the pinned reference grammar, so the
    /// declaration is detected positionally.
    fn peek_is_port_declaration(&self) -> bool {
        let Some(TokenKind::Punctuation(colon)) = self.peek_second_kind() else {
            return false;
        };
        if colon != ":" {
            return false;
        }
        let Some(Token {
            kind: direction_kind,
            ..
        }) = self.tokens.get(self.pos + 2)
        else {
            return false;
        };
        // `in` is a keyword (`for each in …`), `out`/`inout` lex as
        // identifiers — the direction is matched by word text either way.
        let direction = match direction_kind {
            TokenKind::Keyword(word) | TokenKind::Identifier(word) => word.as_str(),
            _ => return false,
        };
        matches!(direction, "in" | "out" | "inout")
            && matches!(
                self.tokens.get(self.pos + 3).map(|t| &t.kind),
                Some(TokenKind::Identifier(id))
                    if id == "simple_port" || id == "event_port" || id == "method_port"
            )
    }

    /// The TLM port or socket kind in the type of the `name: …;` member
    /// at the cursor. TLM is an explicit exclusion (`E0744`).
    fn peek_tlm_kind(&self) -> Option<&'static str> {
        if !matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == ":") {
            return None;
        }
        for token in self.tokens.iter().skip(self.pos + 2) {
            match &token.kind {
                TokenKind::Punctuation(p) if matches!(p.as_str(), ";" | "{" | "}") => break,
                TokenKind::Identifier(word) => {
                    for kind in [
                        "interface_port",
                        "tlm_initiator_socket",
                        "tlm_target_socket",
                    ] {
                        if word == kind {
                            return Some(kind);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn parse_port(&mut self) -> Option<Member> {
        use crate::ast::{PortDecl, PortDirection};
        let start = self.current_span().0;
        let (name, name_span) = self.take_identifier();
        self.expect_punct(":", "E0103", "expected ':' after the port name")?;
        let direction = match self.peek_kind() {
            Some(TokenKind::Keyword(id)) | Some(TokenKind::Identifier(id)) => match id.as_str() {
                "in" => {
                    self.bump();
                    PortDirection::In
                }
                "out" => {
                    self.bump();
                    PortDirection::Out
                }
                "inout" => {
                    self.bump();
                    PortDirection::Inout
                }
                other => {
                    let message =
                        format!("unknown port direction '{other}' (expected in, out or inout)");
                    self.error_here("E0104", &message);
                    return None;
                }
            },
            _ => {
                self.error_here("E0104", "expected a port direction (in, out or inout)");
                return None;
            }
        };
        match self.peek_kind() {
            Some(TokenKind::Identifier(id)) if id == "simple_port" => {
                self.bump();
            }
            // An event port (9.5): carries events, not data — no `of`
            // element type.
            Some(TokenKind::Identifier(id)) if id == "event_port" => {
                self.bump();
                let span = (self.last_end(), self.last_end());
                let element = TypeExpr::Named {
                    name: "event".to_owned(),
                    span,
                };
                if self.eat_keyword("is") {
                    self.eat_keyword("instance");
                }
                self.expect_punct(";", "E0105", "expected ';' after the port declaration")?;
                let end = self.last_end();
                return Some(Member::Port(PortDecl {
                    name,
                    name_span,
                    direction,
                    element,
                    method_type: None,
                    annotations: Vec::new(),
                    span: (start, end),
                }));
            }
            // A method port (9.13): `p: in|out method_port of <method_type>
            // is instance;` — the element names a `method_type`.
            Some(TokenKind::Identifier(id)) if id == "method_port" => {
                self.bump();
                if !self.eat_keyword("of") {
                    self.error_here("E0112", "expected 'of' after 'method_port'");
                    return None;
                }
                let (type_name, type_span) =
                    self.expect_type_name("expected the method_type name after 'of'")?;
                if self.eat_keyword("is") {
                    self.eat_keyword("instance");
                }
                self.expect_punct(";", "E0105", "expected ';' after the port declaration")?;
                let end = self.last_end();
                return Some(Member::Port(PortDecl {
                    name,
                    name_span,
                    direction,
                    element: TypeExpr::Named {
                        name: "method_port".to_owned(),
                        span: type_span,
                    },
                    method_type: Some((type_name, type_span)),
                    annotations: Vec::new(),
                    span: (start, end),
                }));
            }
            _ => {
                self.error_here(
                    "E0104",
                    "expected 'simple_port', 'event_port' or 'method_port'",
                );
                return None;
            }
        }
        if !self.eat_keyword("of") {
            self.error_here("E0112", "expected 'of' after 'simple_port'");
            return None;
        }
        let element = self.parse_type()?;
        // The `is instance` suffix is syntactic in this subset: every
        // simple_port member is treated as an instance.
        if self.eat_keyword("is") {
            self.eat_keyword("instance");
        }
        self.expect_punct(";", "E0105", "expected ';' after the port declaration")?;
        let end = self.last_end();
        Some(Member::Port(PortDecl {
            name,
            name_span,
            direction,
            element,
            method_type: None,
            annotations: Vec::new(),
            span: (start, end),
        }))
    }

    /// `event name;` or `event name is <trigger>;` — the trigger grammar
    /// covers `@path` attachments (dotted, `or`-composed, with `only`/
    /// `unexp` and `cycle` forms) and `rise(cond) @path`-style edge
    /// samples; edge scheduling itself is a later milestone.
    fn parse_event(&mut self) -> Option<Member> {
        let start = self.current_span().0;
        self.bump(); // 'event'
        let (name, name_span) = self.expect_identifier("E0102", "expected event name")?;
        let trigger = if self.eat_keyword("is") {
            Some(self.parse_event_trigger()?)
        } else {
            None
        };
        self.expect_punct(";", "E0105", "expected ';' after the event declaration")?;
        let end = self.last_end();
        Some(Member::Event(crate::ast::EventDecl {
            name,
            name_span,
            trigger,
            // `static event name;` (clause 11.1.4.1): the event of the
            // type itself, emitted as `Type::name`.
            is_static: self.member_static,
            annotations: Vec::new(),
            span: (start, end),
        }))
    }

    /// `[only|unexp] [cycle] item (`or` item)*` where an item is
    /// `@dotted.path` or `routine(cond) @dotted.path`.
    fn parse_event_trigger(&mut self) -> Option<crate::ast::EventTrigger> {
        let modifier = if self.eat_word("only") {
            Some("only".to_owned())
        } else if self.eat_word("unexp") {
            Some("unexp".to_owned())
        } else {
            None
        };
        // `cycle` is a keyword only in this position; `event x is cycle`
        // without a following `@` is not a valid trigger, so the lookahead
        // keeps `cycle` usable as an identifier elsewhere.
        let cycle = self.peek_word_is("cycle")
            && matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "@");
        if cycle {
            self.bump();
        }
        // Grouped guard form: `is (fall(a) and true(b)) @clk` — the
        // sampled path comes after the group and applies to every inner
        // sample.
        if self.eat_punct("(") {
            let mut items = Vec::new();
            let mut group_op: Option<String> = None;
            let mut or_before = Vec::new();
            loop {
                items.push(self.parse_edge_sample()?);
                let op = if self.eat_keyword("and") {
                    "and"
                } else if self.eat_keyword("or") {
                    or_before.push(items.len());
                    "or"
                } else {
                    break;
                };
                // A group joining with both operators keeps no structure
                // in the item list; it is recorded as `mixed` so no
                // consumer reads it as a uniform `and`/`or`.
                group_op = Some(match group_op.as_deref() {
                    Some(previous) if previous != op => "mixed".to_owned(),
                    _ => op.to_owned(),
                });
            }
            self.expect_punct(")", "E0110", "expected ')' to close the trigger group")?;
            self.expect_punct("@", "E0108", "expected '@' in the event trigger")?;
            let path = self.parse_dotted_path()?;
            for item in &mut items {
                if item.path.is_empty() {
                    item.path = path.clone();
                }
            }
            return Some(crate::ast::EventTrigger {
                modifier,
                cycle,
                items,
                group_op,
                or_before,
            });
        }
        let mut items = Vec::new();
        loop {
            let item = self.parse_edge_sample_with_path()?;
            items.push(item);
            if !self.eat_keyword("or") {
                break;
            }
        }
        Some(crate::ast::EventTrigger {
            modifier,
            cycle,
            items,
            group_op: None,
            or_before: Vec::new(),
        })
    }

    /// One `@path` or `routine(cond) @path` sample (grouped-guard form;
    /// the `@path` is filled in by the caller).
    fn parse_edge_sample(&mut self) -> Option<crate::ast::EventTriggerItem> {
        let (routine, condition) = if self.peek_is_edge_routine() {
            let routine = self.take_word()?;
            if !matches!(routine.as_str(), "rise" | "fall" | "change" | "true") {
                self.error_here("E0102", &format!("unknown edge routine '{routine}'"));
                return None;
            }
            self.expect_punct("(", "E0108", "expected '(' after the edge routine")?;
            let condition = self.parse_expr()?;
            self.expect_punct(")", "E0108", "expected ')' after the edge condition")?;
            (Some(routine), Some(condition))
        } else {
            (None, None)
        };
        Some(crate::ast::EventTriggerItem {
            routine,
            path: Vec::new(),
            condition,
        })
    }

    /// One `@path` or `routine(cond) @path` sample of an ungrouped
    /// trigger.
    fn parse_edge_sample_with_path(&mut self) -> Option<crate::ast::EventTriggerItem> {
        let item = self.parse_edge_sample()?;
        self.expect_punct("@", "E0108", "expected '@' in the event trigger")?;
        let path = self.parse_dotted_path()?;
        Some(crate::ast::EventTriggerItem {
            routine: item.routine,
            path,
            condition: item.condition,
        })
    }

    /// A dotted identifier path whose segments may end in the HDL `$`
    /// suffix (`p_smp.clk`, `off_p$`).
    fn parse_dotted_path(&mut self) -> Option<Vec<String>> {
        let mut segments = Vec::new();
        loop {
            let (segment, _) =
                self.expect_identifier("E0102", "expected a path segment in the trigger")?;
            segments.push(segment);
            if !self.eat_punct(".") {
                break;
            }
        }
        Some(segments)
    }

    /// Consume tokens up to (not including) the terminating `;` and
    /// return their concatenated text as an HDL path. Used for `keep
    /// bind … to <hdl_path>` targets, which are simulator-side paths
    /// rather than e expressions.
    fn parse_raw_path_tokens(&mut self) -> Expr {
        let start = self.current_span().0;
        let mut path = String::new();
        while let Some(token) = self.peek() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == ";" => break,
                TokenKind::Identifier(text)
                | TokenKind::Keyword(text)
                | TokenKind::Number(text)
                | TokenKind::Punctuation(text) => path.push_str(text),
                TokenKind::StringLiteral(text) => {
                    path.push('"');
                    path.push_str(text);
                    path.push('"');
                }
            }
            self.bump();
        }
        Expr::HdlPath {
            path,
            span: (start, self.last_end()),
        }
    }

    /// The postfix loop shared by every primary that can carry one:
    /// `.member` access, `.as_a(type)` casts, calls and indexing. Member
    /// names accept keyword spellings (`as_a` is a keyword; predefined
    /// member names such as `kind` may collide with other keywords).
    fn parse_postfix_chain(&mut self, mut expr: Expr, start: Position) -> Option<Expr> {
        loop {
            if self.at_punct(".") {
                self.bump();
                let (member, member_span) = if self.at_identifier() {
                    self.take_identifier()
                } else if let Some(word) = self.take_word() {
                    let span = self.last_end();
                    (word, (span, span))
                } else {
                    self.error_here("E0102", "expected member name after '.'");
                    return None;
                };
                // `expr.as_a(type)` cast.
                if member == "as_a" && self.at_punct("(") {
                    self.bump();
                    let ty = self.parse_type()?;
                    self.expect_punct(")", "E0110", "expected ')' to close the cast")?;
                    expr = Expr::CastAs {
                        expr: Box::new(expr),
                        ty,
                        span: (start, self.last_end()),
                    };
                    continue;
                }
                // 4.17.3: subtype qualifiers in dot access —
                // `struct-exp.qual'qual'...'field`. After the first name,
                // a `'`-joined run of further names makes the whole
                // sequence a qualifier list whose last name is the
                // accessed field (`p.red'good'x`, `p.TRUE'good'red'x`,
                // `p.red'color'x`). The `'`-joined spellings of a full
                // qualifier (`red'color`) and of two short qualifiers
                // (`red`, `color`) have the same token shape. Keep the
                // words so resolution can group them against the chosen
                // view's determinants.
                if self.at_punct("'") {
                    let mut qualifiers = Vec::new();
                    let mut current = (member, member_span);
                    let mut field = current.clone();
                    while self.at_punct("'") {
                        qualifiers.push(WhenQualifier {
                            value: current.0,
                            value_span: current.1,
                            id: None,
                        });
                        self.bump();
                        let (word, word_span) = if self.at_identifier() {
                            self.take_identifier()
                        } else if let Some(word) = self.take_word() {
                            let span = self.last_end();
                            (word, (span, span))
                        } else {
                            self.error_here("E0102", "expected a subtype qualifier after \"'\"");
                            return None;
                        };
                        current = (word, word_span);
                        field = current.clone();
                    }
                    expr = Expr::QualifiedField {
                        base: Box::new(expr),
                        qualifiers,
                        field: field.0,
                        field_span: field.1,
                        span: (start, self.last_end()),
                    };
                    continue;
                }
                expr = Expr::MemberAccess {
                    object: Box::new(expr),
                    name: member,
                    name_span: member_span,
                    span: (start, member_span.1),
                };
            } else if self.at_punct("(") {
                self.bump();
                let mut args = Vec::new();
                let config_call = matches!(&expr, Expr::Ident { name, .. }
                    if matches!(name.as_str(), "set_config" | "set_config_max"));
                if !self.at_punct(")") {
                    loop {
                        if config_call && (args.is_empty() || args.len() % 2 == 1) {
                            // Clause 29.9: category/option positions
                            // are keyword names, not value expressions.
                            let start = self.current_span().0;
                            let Some(name) = self.take_word() else {
                                self.error_here("E0108", "expected a configuration keyword");
                                return None;
                            };
                            args.push(Expr::Ident {
                                name,
                                span: (start, self.last_end()),
                            });
                        } else {
                            args.push(self.parse_expr()?);
                        }
                        if !self.eat_punct(",") {
                            break;
                        }
                    }
                }
                self.expect_punct(")", "E0110", "expected ')' to close the call arguments")?;
                expr = Expr::Call {
                    callee: Box::new(expr),
                    args,
                    span: (start, self.last_end()),
                };
            } else if self.at_punct("[") {
                self.bump();
                let first = self.parse_expr()?;
                if self.eat_punct(":") {
                    // Bit slice: base[high:low].
                    let low = self.parse_expr()?;
                    self.expect_punct("]", "E0107", "expected ']' to close the bit slice")?;
                    expr = Expr::BitSlice {
                        base: Box::new(expr),
                        high: Box::new(first),
                        low: Box::new(low),
                        span: (start, self.last_end()),
                    };
                } else {
                    self.expect_punct("]", "E0107", "expected ']' to close the index expression")?;
                    expr = Expr::Index {
                        base: Box::new(expr),
                        index: Box::new(first),
                        span: (start, self.last_end()),
                    };
                }
            } else {
                break;
            }
        }
        Some(expr)
    }

    /// The keyword or identifier text at the cursor, if any.
    fn peek_word(&self) -> Option<&str> {
        match self.peek_kind() {
            Some(TokenKind::Keyword(k)) => Some(k.as_str()),
            Some(TokenKind::Identifier(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn peek_word_is(&self, word: &str) -> bool {
        self.peek_word() == Some(word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.peek_word_is(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Consume and return the keyword or identifier text at the cursor.
    fn take_word(&mut self) -> Option<String> {
        match self.peek_kind() {
            Some(TokenKind::Keyword(k)) => {
                let text = k.clone();
                self.bump();
                Some(text)
            }
            Some(TokenKind::Identifier(s)) => {
                let text = s.clone();
                self.bump();
                Some(text)
            }
            _ => None,
        }
    }

    /// `rise`/`fall`/`change`/`true` immediately followed by `(` — the
    /// distinguishing lookahead against an `@path` item.
    fn peek_is_edge_routine(&self) -> bool {
        matches!(
            self.peek_word(),
            Some("rise") | Some("fall") | Some("change") | Some("true")
        ) && matches!(
            self.peek_second_kind(),
            Some(TokenKind::Punctuation(p)) if p == "("
        )
    }

    /// One `keep bind` operand: the keyword `empty` (9.13 — the port is
    /// bound to nothing) records as a literal `empty` identifier; any
    /// other operand parses as an expression.
    fn parse_bind_operand(&mut self) -> Option<Expr> {
        if self.eat_keyword("empty") {
            let end = self.last_end();
            Some(Expr::Ident {
                name: "empty".to_owned(),
                span: (end, end),
            })
        } else {
            self.parse_expr()
        }
    }

    /// `E0743`: the constraint starting here holds a temporal obligation,
    /// which generation cannot solve. Reports the first temporal token and
    /// consumes the constraint; `None` leaves ordinary constraints alone.
    fn reject_temporal_constraint(&mut self) -> Option<Expr> {
        let (mut depth, mut at, mut found) = (0usize, self.pos, None);
        // An `evaluate` block holds statements, which have their own rules.
        let mut block: Option<usize> = None;
        let mut evaluating = false;
        while let Some(token) = self.tokens.get(at) {
            match &token.kind {
                TokenKind::Keyword(word) | TokenKind::Identifier(word) if word == "evaluate" => {
                    evaluating = true;
                }
                TokenKind::Punctuation(p) if p == "{" && evaluating && block.is_none() => {
                    block = Some(depth);
                }
                _ => {}
            }
            if found.is_none() && block.is_none() && self.is_temporal_token(at) {
                found = Some(at);
            }
            if let TokenKind::Punctuation(p) = &token.kind {
                match p.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" if depth == 0 => break,
                    ")" | "]" | "}" => {
                        depth -= 1;
                        if block == Some(depth) {
                            (block, evaluating) = (None, false);
                        }
                    }
                    ";" if depth == 0 => break,
                    _ => {}
                }
            }
            at += 1;
        }
        let token = self.tokens.get(found?)?;
        let span = (token.start, token.end);
        let spelled = match &token.kind {
            TokenKind::Keyword(word) | TokenKind::Punctuation(word) => word.clone(),
            _ => String::new(),
        };
        self.diagnostics.push(Diagnostic::new(
            "E0743",
            format!(
                "temporal constraint ('{spelled}') is not supported in generation: a 'keep' \
                 constrains values at one point; state temporal obligations in 'expect' or 'assume'"
            ),
            span.0,
            span.1,
        ));
        self.pos = at;
        Some(Expr::BoolLiteral { value: true, span })
    }

    /// Whether the token at `at` can only belong to a temporal expression.
    fn is_temporal_token(&self, at: usize) -> bool {
        let kind = |index: usize| self.tokens.get(index).map(|t| &t.kind);
        let punct = |index: usize, symbol: &str| matches!(kind(index), Some(TokenKind::Punctuation(p)) if p == symbol);
        match kind(at) {
            Some(TokenKind::Keyword(word)) => match word.as_str() {
                "eventually" | "detach" | "fail" | "exec" => true,
                // `edge() == rise` names an edge kind, so require operands.
                "rise" | "fall" | "change" | "delay" | "true" => punct(at + 1, "("),
                "cycle" => punct(at + 1, "@") || punct(at + 1, ";"),
                _ => false,
            },
            // `@event`, but not the annotation read `@Type.member`.
            Some(TokenKind::Punctuation(p)) if p == "@" => {
                let postfix = at.checked_sub(1).is_some_and(|previous| {
                    matches!(
                        kind(previous),
                        Some(TokenKind::Identifier(_) | TokenKind::Number(_))
                    ) || punct(previous, ")")
                        || punct(previous, "]")
                });
                let mut end = at + 2;
                while punct(end, ".") {
                    end += 2;
                }
                postfix || punct(end, ";") || punct(end, "=>")
            }
            // A sequence `{a; b}` standing as the whole constraint.
            Some(TokenKind::Punctuation(p)) if p == "{" && at == self.pos => {
                let (mut depth, mut sequence, mut index) = (0usize, false, at);
                while kind(index).is_some() {
                    if punct(index, "{") {
                        depth += 1;
                    } else if punct(index, "}") {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    } else if depth == 1 && punct(index, ";") {
                        sequence = true;
                    }
                    index += 1;
                }
                sequence && (punct(index + 1, ";") || punct(index + 1, "@"))
            }
            _ => false,
        }
    }

    fn parse_keep(&mut self) -> Option<KeepConstraint> {
        let start = self.current_span().0;
        self.bump(); // 'keep'
        let is_soft = self.eat_keyword("soft");
        // `keep bind (port, hdl_kind);` — hierarchical HDL binding,
        // recorded as a `bind(a, b)` call and skipped by checking/gen.
        // The template form inside `define … as` bodies is macro
        // machinery and still fails here.
        let is_bind = self.eat_keyword("bind");
        let expr = if is_bind {
            // Both corpus shapes: `keep bind (port, kind);` and the UVM-e
            // `keep bind bfm to hdl_instance;`. The `empty` operand of
            // `keep bind(p, empty)` (9.13: the port is bound to nothing)
            // is a keyword, not an expression — recorded as a literal
            // `empty` identifier the interpreter resolves per position.
            let first = if self.eat_punct("(") {
                let first = self.parse_bind_operand()?;
                self.expect_punct(",", "E0108", "expected ',' between the bind operands")?;
                let second = self.parse_bind_operand()?;
                self.expect_punct(")", "E0108", "expected ')' after the bind operands")?;
                vec![first, second]
            } else {
                let first = self.parse_bind_operand()?;
                self.expect_keyword_word("to")?;
                // The bind target is an HDL instance path (`~/dut/u0`);
                // store it as written rather than forcing it into the e
                // expression grammar.
                let second = self.parse_raw_path_tokens();
                vec![first, second]
            };
            Expr::Call {
                callee: Box::new(Expr::Ident {
                    name: "bind".to_owned(),
                    span: (start, start),
                }),
                args: first,
                span: (start, self.last_end()),
            }
        } else if let Some(rejected) = self.reject_temporal_constraint() {
            rejected
        } else {
            self.parse_expr()?
        };
        self.expect_punct(";", "E0105", "expected ';' after keep constraint")?;
        let end = self.last_end();
        Some(KeepConstraint {
            expr,
            is_soft,
            is_bind,
            annotations: Vec::new(),
            span: (start, end),
        })
    }

    fn parse_type(&mut self) -> Option<TypeExpr> {
        let (start, _) = self.current_span();
        if self.at_punct("[") {
            // Inline enumeral list type: [imm, reg].
            self.bump();
            let mut names = Vec::new();
            loop {
                let (name, _) = self.expect_identifier("E0102", "expected an enumeral name")?;
                names.push(name);
                if !self.eat_punct(",") {
                    break;
                }
            }
            self.expect_punct("]", "E0107", "expected ']' to close the enumeral list")?;
            let end = self.last_end();
            return Some(TypeExpr::InlineEnum {
                names,
                span: (start, end),
            });
        }
        if self.at_punct("<") {
            // A template's formal parameter in a type position
            // (`<type>`, `<key'type>` — clause 8.2): recorded as the raw
            // text between the brackets. The 8.5.4 derived-type default
            // shape `<formal>(bits: exp)` records the width; the
            // substituted scalar actual takes it (8.7).
            self.bump();
            let (name, _) = self.expect_word("E0102", "expected the formal parameter name")?;
            let mut name = name;
            if self.eat_punct("'") {
                let (category, _) = self.expect_word("E0102", "expected the parameter category")?;
                name.push('\'');
                name.push_str(&category);
            }
            self.expect_punct(">", "E0107", "expected '>' to close the formal parameter")?;
            let width = if self.at_punct("(") {
                Some(self.parse_scalar_width()?)
            } else {
                None
            };
            let end = self.last_end();
            return match width {
                Some(width) => Some(TypeExpr::FormalWidth {
                    name,
                    width,
                    span: (start, end),
                }),
                None => Some(TypeExpr::Formal {
                    name,
                    span: (start, end),
                }),
            };
        }
        if self.at_identifier() {
            let (name, span) = self.take_identifier();
            // `typeof(exp)` / `typeof_item(exp)` in a type position
            // (clause 5.9): the static type of the (never evaluated)
            // expression, or its list element type. The argument is
            // recorded as an expression; resolution against the current
            // type information happens during elaboration.
            if (name == "typeof" || name == "typeof_item") && self.at_punct("(") {
                self.bump();
                let expr = self.parse_expr()?;
                self.expect_punct(")", "E0110", "expected ')' to close the typeof expression")?;
                let end = self.last_end();
                return Some(if name == "typeof" {
                    TypeExpr::TypeOf {
                        expr: Box::new(expr),
                        span: (span.0, end),
                    }
                } else {
                    TypeExpr::TypeOfItem {
                        expr: Box::new(expr),
                        span: (span.0, end),
                    }
                });
            }
            // Table 17's long types are predefined scalar names that lex
            // as identifiers — `KEYWORDS` does not list them (the
            // reference grammar treats type names as identifiers), so
            // they are recognized here, ahead of the named-type fallback.
            // Like `uint`/`int`, a `(bits: N)` width specification makes
            // the type a subtype — rejected for the long bases by the
            // well-formedness check (E0207, clause 5.2.3.1).
            if let Some(base) = ScalarBase::from_keyword(&name) {
                let width = if self.at_punct("(") {
                    Some(self.parse_scalar_width()?)
                } else {
                    None
                };
                return Some(TypeExpr::Scalar { base, width, span });
            }
            // A when-qualified type (`NO_CONSTRAINT env` — the subtype
            // modifier naming the variant of the base type, 6.7): the
            // qualifier and the base are both recorded. Chained
            // qualifiers (`LO HI pkt` — 6.7.1's subtype combinations,
            // one value per determinant field) nest: the last
            // identifier is the base, the preceding ones qualify it
            // right-to-left, so the rendered name joins the values in
            // written order (`LO HI pkt`).
            let mut identifiers = vec![(name, span)];
            while self.at_identifier() {
                identifiers.push(self.take_identifier());
            }
            let (name, span) = identifiers.pop().expect("at least one identifier");
            // `deque of int` — a template instantiation in a type
            // position (clause 8.7). `list of` never reaches here: the
            // keyword branch handles it first. Each argument is a type
            // or — for a value parameter — a constant expression
            // (clause 8.5.2).
            let mut ty = if self.eat_keyword("of") {
                let args = if self.eat_punct("(") {
                    let mut args = vec![self.parse_template_argument()?];
                    while self.eat_punct(",") {
                        args.push(self.parse_template_argument()?);
                    }
                    self.expect_punct(
                        ")",
                        "E0110",
                        "expected ')' to close the template arguments",
                    )?;
                    args
                } else {
                    vec![self.parse_template_argument()?]
                };
                let end = self.last_end();
                TypeExpr::TemplateRef {
                    name,
                    args,
                    span: (span.0, end),
                }
            } else {
                TypeExpr::Named { name, span }
            };
            for (value, _) in identifiers.into_iter().rev() {
                ty = TypeExpr::WhenQualified {
                    value,
                    base: Box::new(ty),
                    span: (start, self.last_end()),
                };
            }
            return Some(ty);
        }
        let Some(TokenKind::Keyword(keyword)) = self.peek_kind() else {
            self.error_here("E0104", "expected a type");
            return None;
        };
        let keyword = keyword.clone();
        if keyword == "list" {
            self.bump();
            // Keyed list: `list (key:it) of <type>` — the key expression
            // is recorded (clause 5.2.11's keyed lists).
            let key = if self.at_punct("(") && self.peek_second_is_word("key") {
                self.bump();
                self.expect_keyword_word("key")?;
                self.expect_punct(":", "E0103", "expected ':' after 'key'")?;
                let key = self.parse_expr()?;
                self.expect_punct(")", "E0110", "expected ')' after the key specification")?;
                Some(Box::new(key))
            } else {
                None
            };
            if !self.eat_keyword("of") {
                self.error_here("E0112", "expected 'of' after 'list'");
                return None;
            }
            let element = Box::new(self.parse_type()?);
            let end = element.span().1;
            return Some(TypeExpr::List {
                element,
                key,
                span: (start, end),
            });
        }
        if let Some(base) = ScalarBase::from_keyword(&keyword) {
            self.bump();
            let width =
                if (base == ScalarBase::Uint || base == ScalarBase::Int) && self.at_punct("(") {
                    Some(self.parse_scalar_width()?)
                } else {
                    None
                };
            let end = self.last_end();
            return Some(TypeExpr::Scalar {
                base,
                width,
                span: (start, end),
            });
        }
        if keyword == "file" || keyword == "event" {
            // Predefined non-scalar types (`var f: file`, `ev: event;`);
            // recorded as named types and accepted by the
            // well-formedness check.
            self.bump();
            let end = self.last_end();
            return Some(TypeExpr::Named {
                name: keyword,
                span: (start, end),
            });
        }
        self.error_here("E0104", "expected a type");
        None
    }

    // ---- statements ----

    /// Statements up to (not including) the closing `}` of the enclosing
    /// block.
    fn parse_statements(&mut self) -> Vec<Stmt> {
        let mut statements = Vec::new();
        while self.peek().is_some() && !self.at_punct("}") {
            // `#` directives are actions too (clause 21.3); an excluded
            // branch contributes no statements and the loop continues.
            if self.at_punct("#") {
                if let Some(hash_statements) = self.parse_hash_statements() {
                    statements.extend(hash_statements);
                }
                continue;
            }
            // Clause 4.3.2's pure-syntax brace group in an action
            // position: the group's statements splice into the enclosing
            // list, the same rule the member list applies at 4.3.3 and
            // the module level at 4.3.2. The table expansion (26.2)
            // emits exactly this shape.
            if self.at_punct("{") {
                self.bump();
                statements.extend(self.parse_statements());
                if self.at_punct("}") {
                    self.bump();
                } else {
                    self.error_here("E0107", "expected '}' to close the brace group");
                }
                self.eat_punct(";");
                continue;
            }
            if let Some(statement) = self.parse_statement() {
                statements.push(statement);
            } else {
                self.recover_to_member_boundary();
            }
        }
        statements
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        match self.peek_kind() {
            Some(TokenKind::Keyword(k)) if k == "var" => {
                self.bump();
                let (name, name_span) = self.expect_word("E0102", "expected variable name")?;
                // `var x: t = e;` or the type-inferring `var x := e;`
                // (clause 18) — the inferred type is resolved at run
                // time from the initializer.
                let (ty, init) = if self.eat_punct(":=") {
                    (None, Some(self.parse_expr()?))
                } else {
                    self.expect_punct(":", "E0103", "expected ':' after the variable name")?;
                    let ty = Some(self.parse_type()?);
                    let init = if self.eat_punct("=") {
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    (ty, init)
                };
                self.expect_stmt_semi("expected ';' after variable declaration")?;
                let end = self.last_end();
                Some(Stmt::VarDecl {
                    name,
                    name_span,
                    ty,
                    init,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "if" => self.parse_if_statement(),
            Some(TokenKind::Keyword(k)) if k == "while" => self.parse_while_statement(),
            Some(TokenKind::Keyword(k)) if k == "break" => {
                self.bump();
                self.expect_stmt_semi("expected ';' after 'break'")?;
                let end = self.last_end();
                Some(Stmt::Break { span: (start, end) })
            }
            Some(TokenKind::Keyword(k)) if k == "continue" => {
                self.bump();
                self.expect_stmt_semi("expected ';' after 'continue'")?;
                let end = self.last_end();
                Some(Stmt::Continue { span: (start, end) })
            }
            Some(TokenKind::Keyword(k)) if k == "return" => {
                self.bump();
                let value = if self.at_punct(";") {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect_stmt_semi("expected ';' after 'return'")?;
                let end = self.last_end();
                Some(Stmt::Return {
                    value,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "print" => {
                self.bump();
                let mut exprs = Vec::new();
                if !self.at_punct(";") {
                    loop {
                        exprs.push(self.parse_expr()?);
                        if !self.eat_punct(",") {
                            break;
                        }
                    }
                }
                self.expect_stmt_semi("expected ';' after 'print'")?;
                let end = self.last_end();
                Some(Stmt::Print {
                    exprs,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "gen" => {
                self.bump();
                let expr = self.parse_expr()?;
                self.expect_stmt_semi("expected ';' after 'gen'")?;
                let end = self.last_end();
                Some(Stmt::Gen {
                    expr,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "case" => self.parse_case_statement(),
            Some(TokenKind::Keyword(k)) if k == "wait" => self.parse_wait_statement(),
            Some(TokenKind::Keyword(k)) if k == "sync" => self.parse_sync_statement(),
            Some(TokenKind::Keyword(k)) if k == "repeat" => self.parse_repeat_statement(),
            Some(TokenKind::Keyword(k)) if k == "for" => self.parse_for_statement(),
            Some(TokenKind::Keyword(k)) if k == "emit" => {
                self.bump();
                let target = self.parse_expr()?;
                self.expect_stmt_semi("expected ';' after 'emit'")?;
                let end = self.last_end();
                Some(Stmt::Emit {
                    target,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "start" => {
                self.bump();
                let call = self.parse_expr()?;
                self.expect_stmt_semi("expected ';' after 'start'")?;
                let end = self.last_end();
                Some(Stmt::Start {
                    call,
                    span: (start, end),
                })
            }
            // `compute <call>;` (clause 13) — parsed like `start`;
            // without TCM suspension the two execute the same way.
            Some(TokenKind::Keyword(k)) if k == "compute" => {
                self.bump();
                let call = self.parse_expr()?;
                self.expect_stmt_semi("expected ';' after 'compute'")?;
                let end = self.last_end();
                Some(Stmt::Compute {
                    call,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "check" => {
                // `check [<name>] that <cond> else <stmt-or-block>;`: the
                // `that` keyword is optional in the reference grammar; a
                // check name is an identifier directly before `that`.
                self.bump();
                let name = match self.peek_kind() {
                    Some(TokenKind::Identifier(name)) if self.peek_second_is_word("that") => {
                        let name = name.clone();
                        self.bump();
                        Some(name)
                    }
                    _ => None,
                };
                self.eat_keyword("that");
                let condition = self.parse_expr()?;
                let else_body = if self.eat_keyword("else") {
                    if self.eat_punct("{") {
                        let body = self.parse_statements();
                        self.expect_punct("}", "E0107", "expected '}' to close the check body")?;
                        self.eat_punct(";");
                        body
                    } else {
                        // A single-statement else carries its own `;`.
                        let statement = self.parse_statement()?;
                        vec![statement]
                    }
                } else {
                    self.eat_punct(";");
                    Vec::new()
                };
                let end = self.last_end();
                Some(Stmt::Check {
                    name,
                    condition,
                    else_body,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if k == "do" => {
                // `do <item-field>;` — a sequence body item execution.
                self.bump();
                let (item, _) =
                    self.expect_identifier("E0102", "expected the item field after 'do'")?;
                let mut keeping = Vec::new();
                if self.eat_keyword("keeping") {
                    self.expect_punct("{", "E0106", "expected '{' to open the keeping block")?;
                    while !self.at_punct("}") {
                        if self.at_keyword("keep") {
                            keeping.push(self.parse_keep()?);
                        } else {
                            let expr = match self.reject_temporal_constraint() {
                                Some(rejected) => rejected,
                                None => self.parse_expr()?,
                            };
                            keeping.push(KeepConstraint {
                                span: expr.span(),
                                expr,
                                is_soft: false,
                                is_bind: false,
                                annotations: Vec::new(),
                            });
                            if !self.at_punct("}") {
                                self.expect_punct(
                                    ";",
                                    "E0105",
                                    "expected ';' after the constraint",
                                )?;
                            }
                        }
                    }
                    self.expect_punct("}", "E0107", "expected '}' to close the keeping block")?;
                }
                self.expect_stmt_semi("expected ';' after the do statement")?;
                let end = self.last_end();
                Some(Stmt::SeqDo {
                    item,
                    keeping,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k)) if is_predefined_name(k) => {
                // A statement whose target is a predefined name (`it.x =
                // p_out$;`) — parse as the expression/assignment form.
                let expr = self.parse_expr()?;
                if self.eat_punct("=") {
                    let value = self.parse_expr()?;
                    // The last statement of a block may omit the `;`.
                    if !self.eat_punct(";") && !self.at_punct("}") {
                        self.expect_punct(";", "E0105", "expected ';' after assignment")?;
                    }
                    let end = self.last_end();
                    Some(Stmt::Assign {
                        target: expr,
                        value,
                        span: (start, end),
                    })
                } else if !self.eat_punct(";") && !self.at_punct("}") {
                    self.expect_punct(";", "E0105", "expected ';' after statement")?;
                    let end = self.last_end();
                    Some(Stmt::ExprStmt {
                        expr,
                        span: (start, end),
                    })
                } else {
                    let end = self.last_end();
                    Some(Stmt::ExprStmt {
                        expr,
                        span: (start, end),
                    })
                }
            }
            Some(TokenKind::Keyword(_)) => {
                self.error_here("E0113", "this statement kind is not supported yet");
                self.recover_to_member_boundary();
                None
            }
            _ => {
                let expr = self.parse_expr()?;
                // `field rgf= exp;` (clause 18.6): the `rgf=` operator
                // assigns a concrete value to an already-generated
                // range-generated field. The target's field-ness is the
                // well-formedness pass's business (E0130 there).
                if self.at_punct("rgf=") {
                    self.bump();
                    let value = self.parse_expr()?;
                    // The last statement of a block may omit the `;`.
                    if !self.eat_punct(";") && !self.at_punct("}") {
                        self.expect_punct(";", "E0105", "expected ';' after assignment")?;
                    }
                    let end = self.last_end();
                    return Some(Stmt::RgfAssign {
                        target: expr,
                        value,
                        span: (start, end),
                    });
                }
                if self.eat_punct("=") {
                    let value = self.parse_expr()?;
                    // The last statement of a block may omit the `;`.
                    if !self.eat_punct(";") && !self.at_punct("}") {
                        self.expect_punct(";", "E0105", "expected ';' after assignment")?;
                    }
                    let end = self.last_end();
                    Some(Stmt::Assign {
                        target: expr,
                        value,
                        span: (start, end),
                    })
                } else if self.at_punct("+=") || self.at_punct("-=") {
                    // `x += n` desugars to `x = x + n` (and `-=` likewise);
                    // no other compound operators occur in the corpora.
                    let TokenKind::Punctuation(op) = self.bump().kind else {
                        unreachable!("peeked a compound assignment operator");
                    };
                    let operand = self.parse_expr()?;
                    let value = Expr::Binary {
                        op: if op == "+=" {
                            crate::ast::BinaryOp::Add
                        } else {
                            crate::ast::BinaryOp::Sub
                        },
                        lhs: Box::new(expr.clone()),
                        rhs: Box::new(operand),
                        span: (start, self.last_end()),
                    };
                    self.expect_stmt_semi("expected ';' after assignment")?;
                    let end = self.last_end();
                    Some(Stmt::Assign {
                        target: expr,
                        value,
                        span: (start, end),
                    })
                } else {
                    // The final statement of a `{ .. }` body may omit the
                    // `;` (Specman accepts both spellings).
                    if !self.eat_punct(";") && !self.at_punct("}") {
                        self.expect_punct(";", "E0105", "expected ';' after statement")?;
                    }
                    let end = self.last_end();
                    Some(Stmt::ExprStmt {
                        expr,
                        span: (start, end),
                    })
                }
            }
        }
    }

    /// `if cond { statements } else { statements };` — the braced form only;
    /// `if ... do ..` and loops are a later milestone.
    fn parse_if_statement(&mut self) -> Option<Stmt> {
        // The one-statement `do` form's single statement consumes its
        // own `;` — the tuple's flag tells whether the caller still
        // owes a terminator.
        let (inner, needs_semi) = self.parse_if_inner()?;
        if needs_semi {
            self.expect_stmt_semi("expected ';' after the 'if' statement")?;
        }
        Some(inner)
    }

    /// The `if`/`else if` shape without its statement terminator —
    /// `else if` chains share the outer statement's `;`. The body is
    /// braced, or — with the optional `do` sugar (20.2's NOTE 2) — a
    /// single statement (which consumes its own `;`; the flag is
    /// false). Returns the statement and whether the caller owes a `;`.
    fn parse_if_inner(&mut self) -> Option<(Stmt, bool)> {
        let start = self.current_span().0;
        self.bump(); // 'if'
        let cond = self.parse_expr()?;
        // Both `if cond { .. }`, `if cond then { .. }` and `if cond do
        // <one statement>` are accepted.
        self.eat_keyword("then");
        let do_sugar = self.eat_keyword("do");
        let then_body = if !do_sugar
            && self
                .expect_punct("{", "E0106", "expected '{' to open the 'if' body")
                .is_none()
        {
            self.recover_to_member_boundary();
            return None;
        } else if do_sugar && !self.at_punct("{") {
            // The one-statement `do` form.
            let statement = self.parse_statement()?;
            let end = self.last_end();
            if self.eat_keyword("else") {
                let else_body = if self.at_keyword("if") {
                    let (inner, _) = self.parse_if_inner()?;
                    vec![inner]
                } else if self
                    .expect_punct("{", "E0106", "expected '{' to open the 'else' body")
                    .is_some()
                {
                    let body = self.parse_statements();
                    self.expect_punct("}", "E0107", "expected '}' to close the 'else' body")?;
                    body
                } else {
                    self.recover_to_member_boundary();
                    return None;
                };
                return Some((
                    Stmt::If {
                        cond,
                        then_body: vec![statement],
                        else_body: Some(else_body),
                        span: (start, end),
                    },
                    false,
                ));
            }
            return Some((
                Stmt::If {
                    cond,
                    then_body: vec![statement],
                    else_body: None,
                    span: (start, end),
                },
                false,
            ));
        } else {
            self.parse_statements()
        };
        self.expect_punct("}", "E0107", "expected '}' to close the 'if' body")?;
        let else_body = if self.eat_keyword("else") {
            if self.at_keyword("if") {
                // `else if` chains nest as a one-statement else body.
                let (inner, _) = self.parse_if_inner()?;
                Some(vec![inner])
            } else {
                if self
                    .expect_punct("{", "E0106", "expected '{' to open the 'else' body")
                    .is_none()
                {
                    self.recover_to_member_boundary();
                    return None;
                }
                let body = self.parse_statements();
                self.expect_punct("}", "E0107", "expected '}' to close the 'else' body")?;
                Some(body)
            }
        } else {
            None
        };
        let end = self.last_end();
        Some((
            Stmt::If {
                cond,
                then_body,
                else_body,
                span: (start, end),
            },
            true,
        ))
    }

    /// `while cond { statements };` — other loop forms are a later
    /// milestone.
    fn parse_while_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'while'
        let cond = self.parse_expr()?;
        // The optional `do` sugar (20.2's NOTE 2).
        self.eat_keyword("do");
        if self
            .expect_punct("{", "E0106", "expected '{' to open the 'while' body")
            .is_none()
        {
            self.recover_to_member_boundary();
            return None;
        }
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the 'while' body")?;
        self.expect_stmt_semi("expected ';' after the 'while' statement")?;
        let end = self.last_end();
        Some(Stmt::While {
            cond,
            body,
            span: (start, end),
        })
    }

    /// `repeat [do] { body } until cond;` — the do-while loop (clause
    /// 20.2.3): the body executes at least once.
    fn parse_repeat_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'repeat'
        self.eat_keyword("do");
        if self
            .expect_punct("{", "E0106", "expected '{' to open the 'repeat' body")
            .is_none()
        {
            self.recover_to_member_boundary();
            return None;
        }
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the 'repeat' body")?;
        if !self.eat_keyword("until") {
            self.error_here("E0112", "expected 'until' after the 'repeat' body");
            return None;
        }
        let cond = self.parse_expr()?;
        self.expect_stmt_semi("expected ';' after the 'repeat' statement")?;
        let end = self.last_end();
        Some(Stmt::RepeatUntil {
            body,
            cond,
            span: (start, end),
        })
    }

    /// `case expr { alt: {..}; [a, b]: {..}; default: {..}; };` — the
    /// statement form; alternatives may be grouped with `[a, b]` or
    /// chained with `|`, and the trailing `;` is accepted but not
    /// required after arm bodies.
    fn parse_case_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'case'
        let scrutinee = self.parse_expr()?;
        self.expect_punct("{", "E0106", "expected '{' to open the 'case' body")?;
        let mut arms: Vec<(Vec<Expr>, Vec<Stmt>)> = Vec::new();
        let mut default: Option<Vec<Stmt>> = None;
        while self.peek().is_some() && !self.at_punct("}") {
            let mut alternatives = Vec::new();
            if self.eat_keyword("default") {
                // the default arm: empty alternatives marks it
            } else {
                loop {
                    if self.eat_punct("[") {
                        loop {
                            alternatives.push(self.parse_expr()?);
                            if !self.eat_punct(",") {
                                break;
                            }
                        }
                        self.expect_punct(
                            "]",
                            "E0107",
                            "expected ']' to close the alternative group",
                        )?;
                    } else {
                        alternatives.push(self.parse_expr()?);
                    }
                    if !self.eat_punct("|") {
                        break;
                    }
                }
            }
            self.expect_punct(":", "E0103", "expected ':' after the 'case' alternative")?;
            self.expect_punct("{", "E0106", "expected '{' to open the 'case' arm")?;
            let body = self.parse_statements();
            self.expect_punct("}", "E0107", "expected '}' to close the 'case' arm")?;
            self.eat_punct(";");
            if alternatives.is_empty() {
                default = Some(body);
            } else {
                arms.push((alternatives, body));
            }
        }
        self.expect_punct("}", "E0107", "expected '}' to close the 'case' body")?;
        self.eat_punct(";");
        let end = self.last_end();
        Some(Stmt::Case {
            scrutinee,
            arms,
            default,
            span: (start, end),
        })
    }

    /// `wait cycle;` / `wait [n];` / `wait [n] * cycle;` — normalized to
    /// a cycle-count expression — and the temporal forms `wait <te>;`
    /// (clause 13.2.4: `@event`, sequences, proposition waits, repeats
    /// over non-cycle TEs; the optional `until` word is readability
    /// only, 13.2.4's NOTE). In this v1 kernel time units and cycles
    /// advance the same counter (documented in the interpreter).
    fn parse_wait_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'wait'
        if self.eat_keyword("until") {
            // `until` is readability-only (13.2.4's NOTE): a temporal
            // expression after it is the wait's TE; a plain expression
            // keeps the v1 check-syntax-and-advance-one behavior.
            if self.at_temporal_wait_start() {
                return self.finish_temporal_wait(start);
            }
            self.parse_expr()?;
            let cycles = Expr::IntLiteral {
                text: "1".to_owned(),
                span: (start, self.last_end()),
            };
            return self.finish_numeric_wait(start, cycles);
        }
        if self.eat_keyword("cycle") {
            let cycles = Expr::IntLiteral {
                text: "1".to_owned(),
                span: (start, self.last_end()),
            };
            return self.finish_numeric_wait(start, cycles);
        }
        if self.at_temporal_wait_start() {
            return self.finish_temporal_wait(start);
        }
        if self.at_punct("[") {
            // `wait [n];` / `wait [n]*cycle;` stay the plain numeric
            // wait; a `..` range or a multiplier over a non-cycle TE is
            // a temporal wait (12.2.10–12.2.12).
            let ranged =
                matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == ".");
            if !ranged {
                self.bump(); // '['
                let count = self.parse_expr()?;
                self.expect_punct("]", "E0107", "expected ']' to close the wait count")?;
                if self.at_punct("*") {
                    self.bump(); // '*'
                    if !self.eat_keyword("cycle") {
                        let inner = self.parse_te_prefix()?;
                        let end = self.last_end();
                        let te = crate::ast::TemporalExpr::Repeat {
                            kind: crate::ast::RepeatKind::Fixed,
                            low: Some(count),
                            high: None,
                            te: Box::new(inner),
                        };
                        self.expect_stmt_semi("expected ';' after 'wait'")?;
                        return Some(Stmt::WaitTemporal {
                            te,
                            span: (start, end),
                        });
                    }
                }
                return self.finish_numeric_wait(start, count);
            }
            return self.finish_temporal_wait(start);
        }
        self.expect_punct("[", "E0106", "expected 'cycle' or '[n]' after 'wait'")?;
        let count = self.parse_expr()?;
        self.finish_numeric_wait(start, count)
    }

    /// `sync;` / `sync cycle;` — the bare synchronization action
    /// (13.2.3) — and `sync <te>;` with a temporal expression, which
    /// behaves like the temporal wait.
    fn parse_sync_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'sync'
        let te = if self.at_temporal_wait_start() {
            Some(self.parse_temporal_expr()?)
        } else {
            if self.eat_keyword("cycle") {
                // `sync cycle` — the same bare form with the default
                // sampling event written out.
            }
            None
        };
        self.expect_stmt_semi("expected ';' after 'sync'")?;
        let end = self.last_end();
        Some(Stmt::Sync {
            te,
            span: (start, end),
        })
    }

    /// Whether the next token can begin a temporal expression in wait
    /// position (13.2.4): an event atom, a brace sequence, a tilde
    /// repeat, a prefixed operator or a temporal routine.
    fn at_temporal_wait_start(&self) -> bool {
        if self.at_punct("@") || self.at_punct("{") || self.at_punct("~") {
            return true;
        }
        matches!(
            self.peek_word(),
            Some(
                "true"
                    | "change"
                    | "rise"
                    | "fall"
                    | "not"
                    | "fail"
                    | "eventually"
                    | "detach"
                    | "delay"
            )
        )
    }

    /// Close a temporal wait: the TE is already parsed.
    fn finish_temporal_wait(&mut self, start: crate::lexer::Position) -> Option<Stmt> {
        let te = self.parse_temporal_expr()?;
        self.expect_stmt_semi("expected ';' after 'wait'")?;
        let end = self.last_end();
        Some(Stmt::WaitTemporal {
            te,
            span: (start, end),
        })
    }

    /// Close a numeric wait with the given count expression.
    fn finish_numeric_wait(&mut self, start: crate::lexer::Position, cycles: Expr) -> Option<Stmt> {
        self.expect_stmt_semi("expected ';' after 'wait'")?;
        let end = self.last_end();
        Some(Stmt::Wait {
            cycles,
            span: (start, end),
        })
    }

    /// `for each in <list> do { .. };` and
    /// `for <var> from <a> to <b> { .. };`
    fn parse_for_statement(&mut self) -> Option<Stmt> {
        let start = self.current_span().0;
        self.bump(); // 'for'
        if self.eat_keyword("each") {
            // Optional typed binding: `for each rf_struct (rs) in list` —
            // the element type filter is recorded, not enforced.
            let mut type_filter = None;
            if self.at_identifier()
                && matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
            {
                let (type_name, _) = self.take_identifier();
                type_filter = Some(type_name);
            }
            // Optional named binding: `for each (m) in list do`.
            let var = if self.eat_punct("(") {
                let (name, _) =
                    self.expect_word("E0102", "expected the iterator name after 'for each ('")?;
                self.expect_punct(")", "E0110", "expected ')' after the iterator name")?;
                Some(name)
            } else {
                None
            };
            // `using <index-name> (idx)` — the index binding form; the
            // name is a (dotted) field path, recorded. A full expression
            // parse would swallow `(idx)` as a call.
            let mut using = None;
            let mut index_var = None;
            if self.eat_keyword("using") {
                let (first, first_span) =
                    self.expect_word("E0102", "expected the index field after 'using'")?;
                let mut path = Expr::Ident {
                    name: first,
                    span: first_span,
                };
                while self.at_punct(".") {
                    self.bump();
                    let (segment, segment_span) =
                        self.expect_word("E0102", "expected a path segment after '.'")?;
                    let end = self.last_end();
                    path = Expr::MemberAccess {
                        object: Box::new(path),
                        name: segment,
                        name_span: segment_span,
                        span: (first_span.0, end),
                    };
                }
                using = Some(path);
                self.expect_punct("(", "E0106", "expected '(' before the index name")?;
                let (name, _) =
                    self.expect_word("E0102", "expected the index name after 'using'")?;
                self.expect_punct(")", "E0110", "expected ')' after the index name")?;
                index_var = Some(name);
            }
            self.expect_keyword_word("in")?;
            // `for each in reverse my_list` — iteration in reverse order.
            let reversed = self.eat_keyword("reverse");
            let list = self.parse_expr()?;
            self.eat_keyword("do");
            self.expect_punct("{", "E0106", "expected '{' to open the for-each body")?;
            let body = self.parse_statements();
            self.expect_punct("}", "E0107", "expected '}' to close the for-each body")?;
            self.expect_stmt_semi("expected ';' after the for-each statement")?;
            let end = self.last_end();
            return Some(Stmt::ForEach {
                var,
                type_filter,
                index_var,
                using,
                reversed,
                list,
                body,
                span: (start, end),
            });
        }
        let (var, _) = self.expect_identifier("E0102", "expected the loop variable after 'for'")?;
        self.expect_keyword_word("from")?;
        let from = self.parse_expr()?;
        // `down to` counts down (clause 20); plain `to` counts up.
        let down = self.eat_keyword("down");
        self.expect_keyword_word("to")?;
        let to = self.parse_expr()?;
        // `do` before `{` is the spelled form; both spellings occur.
        self.eat_keyword("do");
        self.expect_punct("{", "E0106", "expected '{' to open the for body")?;
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the for body")?;
        self.expect_stmt_semi("expected ';' after the for statement")?;
        let end = self.last_end();
        Some(Stmt::ForTo {
            var,
            from,
            to,
            down,
            body,
            span: (start, end),
        })
    }

    /// Consume a keyword-word (e.g. `in`, `do`, `from`, `to`) or record
    /// a diagnostic and fail.
    fn expect_keyword_word(&mut self, word: &str) -> Option<()> {
        if self.eat_keyword(word) {
            Some(())
        } else {
            self.error_here("E0102", &format!("expected '{word}'"));
            None
        }
    }

    /// The statement terminator: `;` required, except as the last
    /// statement of a block, where the closing `}` may follow directly
    /// (Specman accepts both spellings).
    fn expect_stmt_semi(&mut self, message: &'static str) -> Option<()> {
        if self.eat_punct(";") || self.at_punct("}") {
            return Some(());
        }
        self.expect_punct(";", "E0105", message)
    }

    // ---- expressions, loosest to tightest binding ----

    fn parse_expr(&mut self) -> Option<Expr> {
        let first = self.parse_binary_level(0)?;
        if self.eat_punct("?") {
            let then_expr = self.parse_expr()?;
            self.expect_punct(":", "E0103", "expected ':' in the ternary expression")?;
            let else_expr = self.parse_expr()?;
            let start = first.span().0;
            let end = else_expr.span().1;
            let ternary = Expr::Ternary {
                cond: Box::new(first),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
                span: (start, end),
            };
            return self.finish_binary_level(0, BINARY_LEVELS[0], ternary);
        }
        Some(first)
    }

    fn parse_binary_level(&mut self, level: usize) -> Option<Expr> {
        match level {
            IN_LEVEL => return self.parse_in_level(),
            MATCH_LEVEL => return self.parse_match_level(),
            ISA_LEVEL => return self.parse_isa_level(),
            _ => {}
        }
        let Some(operators) = binary_row_for(level) else {
            return self.parse_unary();
        };
        let lhs = self.parse_binary_level(level + 1)?;
        self.finish_binary_level(level, operators, lhs)
    }

    /// `expr in [a, b]` / `expr in [low .. high]`, left-associative, at
    /// [`IN_LEVEL`]. The row's other members: the `not in` negation
    /// (Table 12's row) wraps the membership in a unary `not`; a
    /// non-bracket right operand is a general set expression
    /// ([`crate::ast::InSetExpr::Expr`], clause 4.11.6); and the second
    /// binary keyword is `chosen_from` (clause 10.5.8): `target
    /// chosen_from read_only(list)` — the right side must be exactly a
    /// `read_only(exp)` call, whose argument is recorded unwrapped on
    /// [`Expr::ChosenFrom`]; any other right side reports `E0131`.
    fn parse_in_level(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_binary_level(IN_LEVEL + 1)?;
        loop {
            // `not in` — the negated membership, one operator per Table 12.
            let negated = self.at_keyword("not") && self.peek_second_is_keyword("in");
            if !negated && !self.at_keyword("in") && !self.at_keyword("chosen_from") {
                break;
            }
            if self.at_keyword("chosen_from") {
                let start = lhs.span().0;
                self.bump();
                // 10.5.8: the list is read-only — the wrapper is part of
                // the syntax, so a bare list expression (or anything else)
                // on the right side is E0131. `read_only` is a predefined
                // name, not a keyword: the exact identifier followed by
                // the opening parenthesis is the accepted spelling.
                let list = if self.at_identifier_named("read_only") && self.peek_punct_at(1, "(") {
                    self.bump();
                    self.bump();
                    let inner = self.parse_expr()?;
                    self.expect_punct(")", "E0110", "expected ')' to close the read_only list")?;
                    inner
                } else {
                    self.error_here(
                        "E0131",
                        "expected 'read_only(exp)' as the right side of 'chosen_from' (10.5.8)",
                    );
                    // Best-effort recovery: parse the right side as a
                    // plain expression so the constraint (and its `;`)
                    // still parse and only E0131 is reported. The
                    // diagnostics are authoritative.
                    self.parse_expr()?
                };
                let end = self.last_end();
                lhs = Expr::ChosenFrom {
                    target: Box::new(lhs),
                    list: Box::new(list),
                    span: (start, end),
                };
                continue;
            }
            self.bump(); // 'in', or 'not' before it
            if negated {
                self.bump(); // 'in'
            }
            let set = if self.at_punct("[") {
                self.bump();
                let set = self.parse_set_items()?;
                self.expect_set_close(&set)?;
                set
            } else {
                // A general set expression (`x in rgf_get_range(f.a)`,
                // 4.11.6's set-exp) — evaluated to a set value. It parses
                // at the `in` row's operand level, so a looser operator
                // (`a in s && b in t`) splits at the row, not inside the
                // set expression.
                crate::ast::InSetExpr::Expr(Box::new(self.parse_binary_level(IN_LEVEL + 1)?))
            };
            let start = lhs.span().0;
            let end = self.last_end();
            let membership = Expr::InSet {
                element: Box::new(lhs),
                set,
                span: (start, end),
            };
            lhs = if negated {
                Expr::Unary {
                    op: crate::ast::UnaryOp::Not,
                    expr: Box::new(membership),
                    span: (start, end),
                }
            } else {
                membership
            };
        }
        Some(lhs)
    }

    /// Whether the current token is the identifier `name` (keywords and
    /// punctuation do not match).
    fn at_identifier_named(&self, name: &str) -> bool {
        matches!(self.peek_kind(), Some(TokenKind::Identifier(id)) if id == name)
    }

    /// Whether the token `offset` positions past the current one is the
    /// punctuation `symbol` (0 is the current token).
    fn peek_punct_at(&self, offset: usize, symbol: &str) -> bool {
        matches!(
            self.tokens.get(self.pos + offset).map(|t| &t.kind),
            Some(TokenKind::Punctuation(p)) if p == symbol
        )
    }

    /// `lhs ~ pattern` / `lhs !~ pattern` string match (clause 4.12),
    /// left-associative, at [`MATCH_LEVEL`].
    fn parse_match_level(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_binary_level(MATCH_LEVEL + 1)?;
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Punctuation(p)) if p == "~" => BinaryOp::Match,
                Some(TokenKind::Punctuation(p)) if p == "!~" => BinaryOp::NotMatch,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_binary_level(MATCH_LEVEL + 1)?;
            let start = lhs.span().0;
            let end = rhs.span().1;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: (start, end),
            };
        }
        Some(lhs)
    }

    /// `expr is [not] a <type> [(name)]` type check (clause 4.17.1),
    /// left-associative, at [`ISA_LEVEL`]. The optional `(name)` binds a
    /// true match to a local. A bare `is` that does not start this shape
    /// is left for the caller — `is` also appears in member and trigger
    /// syntax.
    fn parse_isa_level(&mut self) -> Option<Expr> {
        let mut lhs = self.parse_binary_level(ISA_LEVEL + 1)?;
        while self.peek_is_type_check() {
            self.bump(); // 'is'
            let negated = self.eat_keyword("not");
            self.bump(); // 'a'
            let ty = self.parse_type()?;
            let binding = if self.eat_punct("(") {
                let (name, _) = self.expect_word("E0102", "expected the binding name")?;
                self.expect_punct(")", "E0110", "expected ')' after the binding name")?;
                Some(name)
            } else {
                None
            };
            let start = lhs.span().0;
            let end = self.last_end();
            lhs = Expr::IsA {
                expr: Box::new(lhs),
                ty,
                binding,
                negated,
                span: (start, end),
            };
        }
        Some(lhs)
    }

    /// `is`, optionally `is not`, directly followed by `a` — the shape of
    /// the type check operator. Multi-token lookahead so a different use of
    /// `is` is never consumed here.
    fn peek_is_type_check(&self) -> bool {
        if !self.at_keyword("is") {
            return false;
        }
        match self.peek_second_kind() {
            Some(TokenKind::Identifier(word)) => word == "a",
            Some(TokenKind::Keyword(word)) if word == "not" => {
                matches!(
                    self.tokens.get(self.pos + 2).map(|t| &t.kind),
                    Some(TokenKind::Identifier(word)) if word == "a"
                )
            }
            _ => false,
        }
    }
    /// The left-associative loop for one precedence level, seeded with an
    /// already-parsed left-hand side.
    fn finish_binary_level(
        &mut self,
        level: usize,
        operators: &[(&str, BinaryOp)],
        mut lhs: Expr,
    ) -> Option<Expr> {
        loop {
            let op = match self.peek_kind() {
                Some(TokenKind::Punctuation(symbol)) => operators
                    .iter()
                    .find(|(text, _)| text == symbol)
                    .map(|(_, op)| *op),
                Some(TokenKind::Keyword(word)) => operators
                    .iter()
                    .find(|(text, _)| *text == word.as_str())
                    .map(|(_, op)| *op),
                _ => None,
            };
            let Some(op) = op else { break };
            self.bump();
            let rhs = self.parse_binary_level(level + 1)?;
            let start = lhs.span().0;
            let end = rhs.span().1;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span: (start, end),
            };
        }
        Some(lhs)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        let (start, _) = self.current_span();
        // `not` is the word-spelled logical negation.
        if self.eat_keyword("not") {
            let inner = self.parse_unary()?;
            let end = inner.span().1;
            return Some(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(inner),
                span: (start, end),
            });
        }
        // A mid-expression `soft` prefix (`a => soft b == 2`) marks the
        // implied constraint as soft; softness inside compound
        // constraints is not modeled yet, so it parses transparently.
        if self.at_keyword("soft") {
            self.bump();
            let inner = self.parse_unary()?;
            let end = inner.span().1;
            return Some(Expr::Paren {
                expr: Box::new(inner),
                span: (start, end),
            });
        }
        let op = match self.peek_kind() {
            Some(TokenKind::Punctuation(p)) => match p.as_str() {
                "!" => Some(UnaryOp::Not),
                "-" => Some(UnaryOp::Negate),
                "+" => Some(UnaryOp::Plus),
                "~" => Some(UnaryOp::BitNot),
                _ => None,
            },
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let inner = self.parse_unary()?;
            let end = inner.span().1;
            return Some(Expr::Unary {
                op,
                expr: Box::new(inner),
                span: (start, end),
            });
        }
        self.parse_primary()
    }

    /// A quoted hierarchical HDL path: `'top.bus[3]'`, `'top.\escaped'`.
    /// The lexer has already recognized the opening quote. The path text is
    /// preserved byte-for-byte for simulator lookup, while the span covers
    /// both quotes.
    fn parse_quoted_hdl_path(&mut self, start: Position) -> Option<Expr> {
        let open = self.bump();
        debug_assert!(matches!(open.kind, TokenKind::Punctuation(ref p) if p == "'"));
        let mut path = String::new();
        let mut previous_end = open.end;
        let mut after_dot = false;
        loop {
            let (next_start, _) = self.current_span();
            if next_start.byte != previous_end.byte {
                self.error_here(
                    "E0102",
                    "whitespace is not allowed inside a quoted HDL path",
                );
                return None;
            }
            if self.at_punct("'") {
                self.error_here(
                    "E0102",
                    if after_dot {
                        "expected a path segment after '.'"
                    } else {
                        "expected a path segment after the opening quote"
                    },
                );
                return None;
            }
            if !self.parse_hdl_path_segment(&mut path, previous_end) {
                return None;
            }
            previous_end = self.last_end();
            loop {
                while self.at_punct("[") {
                    if !self.parse_hdl_path_index(&mut path, previous_end) {
                        return None;
                    }
                    previous_end = self.last_end();
                }
                if self.at_punct("\\") {
                    // An escaped identifier may directly follow a name
                    // (`name\escaped`), with no hierarchy dot.
                    if !self.parse_hdl_path_segment(&mut path, previous_end) {
                        return None;
                    }
                    previous_end = self.last_end();
                    continue;
                }
                break;
            }
            if self.at_punct(".") {
                let dot = self.bump();
                path.push('.');
                previous_end = dot.end;
                after_dot = true;
                continue;
            }
            if self.at_punct("'") {
                let quote = self.bump();
                if quote.start.byte != previous_end.byte {
                    self.error_here(
                        "E0102",
                        "whitespace is not allowed inside a quoted HDL path",
                    );
                    return None;
                }
                break;
            }
            if self.at_punct("]") {
                self.error_here("E0102", "unexpected ']' in the quoted HDL path");
                return None;
            }
            self.error_here(
                "E0102",
                "expected '.' or a closing quote in the quoted path",
            );
            return None;
        }
        let end = self.last_end();
        Some(Expr::HdlPath {
            path,
            span: (start, end),
        })
    }

    /// One segment of a quoted HDL path. A leading `\` starts an escaped
    /// HDL identifier; its spelling is copied verbatim until the next `.`,
    /// `[`, or closing quote. Ordinary segments accept identifier, keyword
    /// and numeric spellings because HDL names may coincide with e words.
    /// Returns false after recording a diagnostic.
    fn parse_hdl_path_segment(&mut self, path: &mut String, previous_end: Position) -> bool {
        let Some(token) = self.peek().cloned() else {
            self.error_here(
                "E0102",
                "expected a path segment before the end of the source",
            );
            return false;
        };
        if token.start.byte != previous_end.byte {
            self.error_here(
                "E0102",
                "whitespace is not allowed inside a quoted HDL path",
            );
            return false;
        }
        if self.at_punct("\\") {
            let backslash = self.bump();
            path.push('\\');
            let mut previous_end = backslash.end;
            let mut any = false;
            while let Some(token) = self.peek().cloned() {
                if self.at_punct(".")
                    || self.at_punct("[")
                    || self.at_punct("'")
                    || self.at_punct(";")
                {
                    break;
                }
                if token.start.byte != previous_end.byte {
                    self.error_here(
                        "E0102",
                        "whitespace is not allowed inside a quoted HDL path",
                    );
                    return false;
                }
                path.push_str(&Self::token_text(&token));
                previous_end = token.end;
                self.bump();
                any = true;
            }
            if !any {
                self.error_here("E0102", "expected an escaped HDL identifier after '\\'");
                return false;
            }
            return true;
        }
        match token.kind {
            TokenKind::Identifier(_) | TokenKind::Keyword(_) | TokenKind::Number(_) => {
                path.push_str(&Self::token_text(&token));
                self.bump();
                true
            }
            _ => {
                self.error_here(
                    "E0102",
                    if path.is_empty() {
                        "expected a path segment after the opening quote"
                    } else {
                        "expected a path segment after '.'"
                    },
                );
                false
            }
        }
    }

    /// One `[...]` index of a quoted HDL path. Index text is copied
    /// verbatim; brackets may nest, but the path's closing quote may not
    /// appear before the matching `]`. Returns false after recording a
    /// diagnostic.
    fn parse_hdl_path_index(&mut self, path: &mut String, previous_end: Position) -> bool {
        let open = self.bump();
        if open.start.byte != previous_end.byte {
            self.error_here(
                "E0102",
                "whitespace is not allowed inside a quoted HDL path",
            );
            return false;
        }
        path.push('[');
        let mut previous_end = open.end;
        let mut depth = 1usize;
        let mut any = false;
        loop {
            let Some(token) = self.peek().cloned() else {
                self.error_here("E0102", "expected ']' to close the indexed HDL path");
                return false;
            };
            if token.start.byte != previous_end.byte {
                self.error_here(
                    "E0102",
                    "whitespace is not allowed inside a quoted HDL path",
                );
                return false;
            }
            if self.at_punct("[") {
                depth += 1;
                path.push('[');
                self.bump();
                previous_end = token.end;
                any = true;
                continue;
            }
            if self.at_punct("]") {
                if !any {
                    self.error_here("E0102", "expected an index expression inside '[...]'");
                    return false;
                }
                depth -= 1;
                path.push(']');
                self.bump();
                previous_end = token.end;
                if depth == 0 {
                    return true;
                }
                continue;
            }
            if self.at_punct("'") {
                self.error_here(
                    "E0102",
                    "expected ']' before the closing quote in the indexed HDL path",
                );
                return false;
            }
            if self.at_punct(";") {
                self.error_here("E0102", "expected ']' before ';' in the indexed HDL path");
                return false;
            }
            path.push_str(&Self::token_text(&token));
            self.bump();
            previous_end = token.end;
            any = true;
        }
    }

    /// The exact source spelling of one token. String literals are
    /// re-quoted because their token value excludes the delimiters.
    fn token_text(token: &Token) -> String {
        match &token.kind {
            TokenKind::Keyword(text)
            | TokenKind::Identifier(text)
            | TokenKind::Number(text)
            | TokenKind::Punctuation(text) => text.clone(),
            TokenKind::StringLiteral(value) => {
                let mut text = String::with_capacity(value.len() + 2);
                text.push('"');
                text.push_str(value);
                text.push('"');
                text
            }
        }
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        let (start, end) = self.current_span();
        // A template's value parameter in an expression position
        // (`return <depth'exp>;`, clause 8.5.2) — the raw `tag'exp`
        // text between the angle brackets, substituted with the
        // instance's constant actual at instantiation. A binary `<`
        // comparison never reaches primary position.
        if self.at_punct("<") {
            self.bump();
            let (name, _) = self.expect_word("E0102", "expected the formal parameter name")?;
            let mut name = name;
            if self.eat_punct("'") {
                let (word, _) = self.expect_word("E0102", "expected the parameter category")?;
                name.push('\'');
                name.push_str(&word);
            }
            self.expect_punct(">", "E0107", "expected '>' to close the formal parameter")?;
            let formal_end = self.last_end();
            let formal = Expr::Formal {
                name,
                span: (start, formal_end),
            };
            return self.parse_postfix_chain(formal, start);
        }
        // `.field` — the implicit-`it` shorthand for `it.field` (an
        // inline `do ... keeping { .f == 1 }` constraint, a list
        // pseudo-method's per-item expression).
        if self.at_punct(".") {
            self.bump();
            let (name, name_span) = self.expect_word("E0102", "expected a field name after '.'")?;
            let member = Expr::MemberAccess {
                object: Box::new(Expr::Ident {
                    name: "it".to_owned(),
                    span: (start, end),
                }),
                name,
                name_span,
                span: (start, name_span.1),
            };
            return self.parse_postfix_chain(member, start);
        }
        // `new [<type>] [with { assignments }]` — instance creation
        // (clause 6.3). The type is optional (`var p: packet = new;`).
        // Evaluation is staged: instances come from declared fields and
        // typed locals today.
        if self.at_keyword("new") {
            self.bump();
            let ty = if self.at_identifier()
                || self.at_punct("<")
                || matches!(self.peek_kind(), Some(TokenKind::Keyword(k)) if {
                    ScalarBase::from_keyword(k).is_some() || k == "list"
                }) {
                Some(self.parse_type()?)
            } else {
                None
            };
            let inits = if self.eat_keyword("with") {
                self.expect_punct("{", "E0106", "expected '{' to open the 'with' block")?;
                let inits = self.parse_statements();
                self.expect_punct("}", "E0107", "expected '}' to close the 'with' block")?;
                inits
            } else {
                Vec::new()
            };
            let end = self.last_end();
            let new_expr = Expr::New {
                ty,
                inits,
                span: (start, end),
            };
            return self.parse_postfix_chain(new_expr, start);
        }
        // `select { <weight> : <choice>; .. }` — a weighted distribution
        // (clause 10). Weights parse; choices are recorded verbatim
        // (paren-aware, so `normal(a, b)` keeps its comma and inner
        // tokens). The sampler treats select constraints as no-ops until
        // the distribution arc.
        if self.at_keyword("select") {
            self.bump();
            self.expect_punct("{", "E0106", "expected '{' to open the select block")?;
            let mut arms = Vec::new();
            while !self.at_punct("}") && self.peek().is_some() {
                if self.at_punct(";") {
                    self.bump();
                    continue;
                }
                let weight = self.parse_expr()?;
                self.expect_punct(":", "E0103", "expected ':' after the select weight")?;
                let mut choice = Vec::new();
                let mut depth = 0usize;
                while let Some(token) = self.peek() {
                    match &token.kind {
                        TokenKind::Punctuation(p) if p == ";" && depth == 0 => break,
                        TokenKind::Punctuation(p) if p == "}" && depth == 0 => break,
                        TokenKind::Punctuation(p) if p == "(" => {
                            depth += 1;
                            choice.push(self.bump());
                        }
                        TokenKind::Punctuation(p) if p == ")" => {
                            depth = depth.saturating_sub(1);
                            choice.push(self.bump());
                        }
                        _ => choice.push(self.bump()),
                    }
                }
                if choice.is_empty() {
                    self.error_here("E0108", "expected the select choice");
                    return None;
                }
                self.eat_punct(";");
                arms.push(crate::ast::SelectArm { weight, choice });
            }
            self.expect_punct("}", "E0107", "expected '}' to close the select block")?;
            let end = self.last_end();
            let select = Expr::Select {
                arms,
                span: (start, end),
            };
            return self.parse_postfix_chain(select, start);
        }
        // Predefined e names that appear as bare values in real code
        // (see PREDEFINED_NAMES); treated as plain identifiers in
        // expression position.
        if let Some(TokenKind::Keyword(word)) = self.peek_kind()
            && is_predefined_name(word)
        {
            let name = word.clone();
            self.bump();
            let ident = Expr::Ident {
                name,
                span: (start, end),
            };
            // These names take the same postfix chain as identifiers
            // (`it.a`, `append(s, index, …)` — call args parse through
            // here too).
            return self.parse_postfix_chain(ident, start);
        }
        match self.peek_kind() {
            // `@name` — the annotation type in expression position
            // (clause 35.4): the receiver of the annotation API's
            // static methods (`@development.get_all_annotations()`).
            // The postfix chain reads the member access; a bare
            // `@name` has no value (a run-time error).
            Some(TokenKind::Punctuation(p)) if p == "@" => {
                self.bump(); // '@'
                let (name, _) =
                    self.expect_word("E0102", "expected the annotation type name after '@'")?;
                let end = self.last_end();
                let expr = Expr::AnnotationTypeRef {
                    name,
                    span: (start, end),
                };
                self.parse_postfix_chain(expr, start)
            }
            // `[a, b, c]` / `[lo..hi]` / `[]` — a set literal (5.2.12) in
            // expression position (the same shape `in` and `in_table`
            // take). Index and bit-slice brackets are postfix: they only
            // follow an expression, so a leading `[` is always a set.
            Some(TokenKind::Punctuation(p)) if p == "[" => {
                self.bump();
                let items = if self.at_punct("]") {
                    crate::ast::InSetExpr::Items(Vec::new())
                } else {
                    self.parse_set_items()?
                };
                self.expect_punct("]", "E0107", "expected ']' to close the set literal")?;
                let end = self.last_end();
                let set = Expr::SetLiteral {
                    items,
                    span: (start, end),
                };
                self.parse_postfix_chain(set, start)
            }
            // `{ e1; e2; ... }` — the list-concat operand (clause 4.6,
            // Table 12): each `;`-separated element expression contributes
            // itself to a fresh list (a list element contributes its items
            // at run time). In expression position only; statement and
            // member bodies reach their `{` through their own parsers.
            Some(TokenKind::Punctuation(p)) if p == "{" => {
                self.bump();
                let mut items = Vec::new();
                while !self.at_punct("}") {
                    items.push(self.parse_expr()?);
                    if !self.eat_punct(";") {
                        break;
                    }
                }
                self.expect_punct("}", "E0107", "expected '}' to close the list concat")?;
                let end = self.last_end();
                let concat = Expr::ListConcat {
                    items,
                    span: (start, end),
                };
                self.parse_postfix_chain(concat, start)
            }
            // `%{ e1, e2, ... }` — the bit-concatenation operand (clause
            // 4.6, Table 12); the first element is the most significant.
            Some(TokenKind::Punctuation(p)) if p == "%" && self.peek_second_is_punct("{") => {
                self.bump();
                self.bump();
                let mut items = Vec::new();
                loop {
                    items.push(self.parse_expr()?);
                    if !self.eat_punct(",") {
                        break;
                    }
                }
                self.expect_punct("}", "E0107", "expected '}' to close the bit concat")?;
                let end = self.last_end();
                let concat = Expr::BitConcat {
                    items,
                    span: (start, end),
                };
                self.parse_postfix_chain(concat, start)
            }
            Some(TokenKind::Number(_)) => {
                let token = self.bump();
                let TokenKind::Number(text) = token.kind else {
                    unreachable!("peeked a number");
                };
                let expr = if text.contains('\'') {
                    let character = text.starts_with("0c") || text.starts_with("0C");
                    if !character && let Err(error) = crate::numeral::parse_based(&text) {
                        self.diagnostics.push(Diagnostic::new(
                            error.code(),
                            error.message(&text),
                            start,
                            end,
                        ));
                    }
                    // A based literal may be sliced or indexed
                    // (`8'b10x1[3:0]`, LANG-29).
                    let literal = Expr::BitLiteral {
                        text,
                        span: (start, end),
                    };
                    return self.parse_postfix_chain(literal, start);
                } else if looks_like_real(&text) {
                    Expr::RealLiteral {
                        text,
                        span: (start, end),
                    }
                } else {
                    Expr::IntLiteral {
                        text,
                        span: (start, end),
                    }
                };
                Some(expr)
            }
            Some(TokenKind::StringLiteral(_)) => {
                let token = self.bump();
                let TokenKind::StringLiteral(value) = token.kind else {
                    unreachable!("peeked a string");
                };
                Some(Expr::StringLiteral {
                    value,
                    span: (start, end),
                })
            }
            Some(TokenKind::Keyword(k))
                if k == "TRUE" || k == "FALSE" || k == "true" || k == "false" =>
            {
                let value = k == "TRUE" || k == "true";
                self.bump();
                Some(Expr::BoolLiteral {
                    value,
                    span: (start, end),
                })
            }
            Some(TokenKind::Identifier(name))
                if name == "set_of_values" || name == "full_set_of_values" =>
            {
                // 5.10.5/5.10.6: the argument is a TYPE (a numeric or
                // enumeral type), not an expression.
                let (name, _) = self.take_identifier();
                let full = name == "full_set_of_values";
                if self.at_punct("(") {
                    self.bump();
                    let ty = self.parse_type()?;
                    self.expect_punct(
                        ")",
                        "E0110",
                        "expected ')' to close the set_of_values argument",
                    )?;
                    let end = self.last_end();
                    let expr = Expr::SetOfValues {
                        ty,
                        full,
                        span: (start, end),
                    };
                    return self.parse_postfix_chain(expr, start);
                }
                let expr = Expr::Ident {
                    name,
                    span: (start, end),
                };
                self.parse_postfix_chain(expr, start)
            }
            Some(TokenKind::Identifier(name)) if name == "evaluate" => {
                // `evaluate [type] [(var)] { action; ... }` (clause
                // 4.17.7). `evaluate` is not a Table 8 keyword — a
                // program may also name a field or method `evaluate` —
                // so the construct is recognized by position and the
                // recognizer backtracks to a plain identifier when the
                // tokens after `evaluate` do not fit it.
                let (before, reported) = (self.pos, self.diagnostics.len());
                match self.try_parse_evaluate(start) {
                    Some(expr) => Some(expr),
                    // The recognizer committed to an evaluate block and
                    // then failed (an unclosed body, for one): its error
                    // stands, there is no identifier to fall back to.
                    None if self.pos != before => {
                        if self.diagnostics.len() == reported {
                            self.error_here("E0108", "expected an expression");
                        }
                        None
                    }
                    None => {
                        let (name, _) = self.take_identifier();
                        let expr = Expr::Ident {
                            name,
                            span: (start, end),
                        };
                        self.parse_postfix_chain(expr, start)
                    }
                }
            }
            Some(TokenKind::Identifier(_)) => {
                let (name, _) = self.take_identifier();
                // `Type::member` — the static access (clause 4.17.4):
                // `::` after a type name in expression position. One
                // construct covers the static field value, the static
                // method call (the access in a call's callee position)
                // and the static event (`emit`/`on` targets). A path may
                // start here and continue through non-static fields, so
                // the access joins the postfix chain.
                if self.at_punct("::") {
                    self.bump();
                    let (member, member_span) =
                        self.expect_identifier("E0102", "expected a member name after '::'")?;
                    let end = self.last_end();
                    let access = Expr::StaticAccess {
                        type_name: name,
                        member,
                        member_span,
                        span: (start, end),
                    };
                    return self.parse_postfix_chain(access, start);
                }
                let expr = Expr::Ident {
                    name,
                    span: (start, end),
                };
                // Postfix chain: member access, calls, indexing.
                self.parse_postfix_chain(expr, start)
            }
            Some(TokenKind::Punctuation(p)) if p == "'" => {
                // Quoted hierarchical HDL path: 'path.to.signal',
                // 'memory[3].data' or an escaped HDL identifier.
                self.parse_quoted_hdl_path(start)
            }
            Some(TokenKind::Punctuation(p)) if p == "(" => {
                // `(exp1, ..., expN) [not] in_table { row; row; ... }`
                // (clause 4.11.8): a parenthesized comma list is an
                // expression only in this construct, so the whole
                // `tuple in_table` shape parses atomically here. The
                // decision is made with a token scan (matching `)`, then
                // the `[not] in_table` follow), never by backtracking.
                if self.paren_group_followed_by_in_table() {
                    return self.parse_in_table(start);
                }
                self.bump();
                let inner = self.parse_expr()?;
                self.expect_punct(")", "E0110", "expected ')' to close the expression")?;
                let end = self.last_end();
                let paren = Expr::Paren {
                    expr: Box::new(inner),
                    span: (start, end),
                };
                // `(a == 1).as_a(bool)` — parenthesized primaries take
                // the same postfix chain as identifiers.
                self.parse_postfix_chain(paren, start)
            }
            Some(TokenKind::Punctuation(p)) if matches!(p.as_str(), "&" | "|" | "^") => {
                // LANG-29: a prefix `&`, `|` or `^` (also after `~`) is a
                // reduction operator, a documented non-goal.
                self.error_here(
                    "E0860",
                    "reduction operators (unary '&', '|', '^' and their negations) are not supported",
                );
                None
            }
            _ => {
                self.error_here("E0108", "expected an expression");
                None
            }
        }
    }

    /// Whether the `(` at the current position opens a parenthesized
    /// group whose matching `)` is directly followed by `[not] in_table`
    /// — the shape of the clause 4.11.8 membership test. Decided by a
    /// token scan over the group (parenthesis depth counting), never by
    /// backtracking; unbalanced input reports false and the regular
    /// parenthesized-expression parse produces its own diagnostic.
    fn paren_group_followed_by_in_table(&self) -> bool {
        let Some(close) = self.matching_paren_index() else {
            return false;
        };
        let follow = |offset: usize| self.tokens.get(close + 1 + offset).map(|t| &t.kind);
        match follow(0) {
            Some(TokenKind::Keyword(k)) if k == "in_table" => true,
            Some(TokenKind::Keyword(k)) if k == "not" => {
                matches!(follow(1), Some(TokenKind::Keyword(k)) if k == "in_table")
            }
            _ => false,
        }
    }

    /// The token index of the `)` matching the `(` at the current
    /// position, if the group is balanced in the remaining tokens.
    fn matching_paren_index(&self) -> Option<usize> {
        let mut depth: usize = 0;
        for (offset, token) in self.tokens[self.pos..].iter().enumerate() {
            match &token.kind {
                TokenKind::Punctuation(p) if p == "(" => depth += 1,
                TokenKind::Punctuation(p) if p == ")" => {
                    depth = depth.wrapping_sub(1);
                    if depth == 0 {
                        return Some(self.pos + offset);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// `(exp1, ..., expN) [not] in_table { row; row; ... }` (clause
    /// 4.11.8). Called with the current token at the opening `(`. Every
    /// row must carry exactly N elements; a different count reports
    /// `E0121` at the row's first element and the parse continues.
    fn parse_in_table(&mut self, start: Position) -> Option<Expr> {
        self.bump(); // '('
        let mut tuple = Vec::new();
        if !self.at_punct(")") {
            loop {
                tuple.push(self.parse_expr()?);
                if !self.eat_punct(",") {
                    break;
                }
            }
        }
        self.expect_punct(")", "E0110", "expected ')' to close the in_table tuple")?;
        let negated = self.eat_keyword("not");
        if !self.eat_keyword("in_table") {
            self.error_here("E0108", "expected 'in_table' after the tuple");
            return None;
        }
        self.expect_punct("{", "E0106", "expected '{' to open the in_table rows")?;
        let mut rows: Vec<Vec<TableElem>> = Vec::new();
        while !self.at_punct("}") && self.peek().is_some() {
            if self.eat_punct(";") {
                // The separator between rows (also the optional trailing
                // one before '}').
                continue;
            }
            let mut row = Vec::new();
            let mut first_span: Option<crate::ast::Span> = None;
            loop {
                let element_start = self.current_span().0;
                let element = self.parse_table_row_element()?;
                if first_span.is_none() {
                    first_span = Some((element_start, self.last_end()));
                }
                row.push(element);
                if !self.eat_punct(",") {
                    break;
                }
            }
            if row.len() != tuple.len()
                && let Some((row_start, row_end)) = first_span
            {
                self.diagnostics.push(Diagnostic::new(
                    "E0121",
                    format!(
                        "in_table row has {} elements, tuple has {}",
                        row.len(),
                        tuple.len()
                    ),
                    row_start,
                    row_end,
                ));
            }
            rows.push(row);
            if !self.eat_punct(";") {
                break;
            }
        }
        self.expect_punct("}", "E0107", "expected '}' to close the in_table rows")?;
        let end = self.last_end();
        Some(Expr::InTable {
            tuple,
            rows,
            negated,
            span: (start, end),
        })
    }

    /// One element of an `in_table` row (clause 4.11.8): a set literal
    /// `[a, b]` / `[lo..hi]` (matched by `in`), `set_of_values(T)` /
    /// `full_set_of_values(T)` (matched by `in` over the type's value
    /// set), or any other expression (a scalar, matched by `==`).
    fn parse_table_row_element(&mut self) -> Option<TableElem> {
        if self.at_punct("[") {
            self.bump();
            let set = self.parse_set_items()?;
            self.expect_set_close(&set)?;
            return Some(TableElem::Set(set));
        }
        match self.parse_expr()? {
            Expr::SetOfValues { ty, full, .. } => Some(TableElem::TypeSet { ty, full }),
            other => Some(TableElem::Scalar(other)),
        }
    }

    /// The items of a non-empty bracket set literal (clause 5.2.12),
    /// with the opening `[` consumed and the closing `]` left for the
    /// caller: a comma-separated list whose items are single values or
    /// inclusive `low .. high` ranges. A pure value list is
    /// [`InSetExpr::Items`], a lone range is [`InSetExpr::Range`], and a
    /// list that mixes the two (`[3, 7 .. 9]`, LANG-21) is
    /// [`InSetExpr::Union`] of value runs and ranges in source order.
    fn parse_set_items(&mut self) -> Option<InSetExpr> {
        let mut parts: Vec<InSetExpr> = Vec::new();
        loop {
            let first = self.parse_expr()?;
            if self.eat_punct("..") {
                let high = self.parse_expr()?;
                parts.push(InSetExpr::Range(Box::new(first), Box::new(high)));
            } else if let Some(InSetExpr::Items(run)) = parts.last_mut() {
                run.push(first);
            } else {
                parts.push(InSetExpr::Items(vec![first]));
            }
            if !self.eat_punct(",") {
                break;
            }
        }
        Some(if parts.len() == 1 {
            parts.pop().expect("one part")
        } else {
            InSetExpr::Union(parts)
        })
    }

    /// Expect the `]` closing a set literal parsed by
    /// [`Self::parse_set_items`].
    fn expect_set_close(&mut self, set: &InSetExpr) -> Option<()> {
        let message = if matches!(set, InSetExpr::Range(..)) {
            "expected ']' to close the range"
        } else {
            "expected ']' to close the set"
        };
        self.expect_punct("]", "E0107", message)
    }

    /// Try to parse `evaluate [type] [(var)] { action; ... }` (clause
    /// 4.17.7) with the current token at `evaluate`. `None` means the
    /// tokens after `evaluate` do not fit the construct — a field or
    /// method may legitimately be named `evaluate` — and position plus
    /// any speculative diagnostics are restored so the caller parses a
    /// plain identifier. Once the shape commits (a `{` body follows),
    /// failures are real parse errors.
    fn try_parse_evaluate(&mut self, start: Position) -> Option<Expr> {
        let saved_pos = self.pos;
        let saved_diagnostics = self.diagnostics.len();
        self.bump(); // 'evaluate'
        // `evaluate { ... }` — no type, no named variable.
        // `evaluate (var) { ... }` — a variable without a type. The
        // three-token shape `( name ) {` cannot be a call: an expression
        // position never continues with a `{` body after a call.
        let var_only = self.at_punct("(")
            && matches!(self.peek_second_kind(), Some(TokenKind::Identifier(_)))
            && matches!(
                self.tokens.get(self.pos + 2).map(|t| &t.kind),
                Some(TokenKind::Punctuation(p)) if p == ")"
            )
            && matches!(
                self.tokens.get(self.pos + 3).map(|t| &t.kind),
                Some(TokenKind::Punctuation(p)) if p == "{"
            );
        let (ty, var) = if self.at_punct("{") {
            (None, None)
        } else if var_only {
            self.bump(); // '('
            let (name, _) = self.take_identifier();
            self.expect_punct(")", "E0110", "expected ')' after the evaluate variable")?;
            (None, Some(name))
        } else if self.at_identifier() || self.at_scalar_type_keyword() || self.at_keyword("list") {
            // A scalar type followed directly by `( name ) {` — the name
            // is the evaluate variable, not a `(bits: n)` width
            // specification, so the shape is decided here and the scalar
            // type is taken without a width.
            if self.at_scalar_type_keyword()
                && matches!(self.peek_second_kind(), Some(TokenKind::Punctuation(p)) if p == "(")
                && matches!(
                    self.tokens.get(self.pos + 2).map(|t| &t.kind),
                    Some(TokenKind::Identifier(_))
                )
                && matches!(
                    self.tokens.get(self.pos + 3).map(|t| &t.kind),
                    Some(TokenKind::Punctuation(p)) if p == ")"
                )
                && matches!(
                    self.tokens.get(self.pos + 4).map(|t| &t.kind),
                    Some(TokenKind::Punctuation(p)) if p == "{"
                )
            {
                let (type_start, type_end) = self.current_span();
                let token = self.bump();
                let TokenKind::Keyword(word) = token.kind else {
                    unreachable!("peeked a scalar type keyword");
                };
                let Some(base) = ScalarBase::from_keyword(&word) else {
                    unreachable!("at_scalar_type_keyword checked the word");
                };
                self.bump(); // '('
                let (name, _) = self.take_identifier();
                self.expect_punct(")", "E0110", "expected ')' after the evaluate variable")?;
                let ty = TypeExpr::Scalar {
                    base,
                    width: None,
                    span: (type_start, type_end),
                };
                let var = Some(name);
                self.expect_punct("{", "E0106", "expected '{' to open the evaluate block")?;
                let body = self.parse_statements();
                self.expect_punct("}", "E0107", "expected '}' to close the evaluate block")?;
                self.check_evaluate_body(&body);
                let end = self.last_end();
                return Some(Expr::Evaluate {
                    ty: Some(ty),
                    var,
                    body,
                    span: (start, end),
                });
            }
            // A type: parsed speculatively — when no `(var)` or `{`
            // follows, this was not an evaluate block after all.
            let ty = self.parse_type()?;
            let var = if self.at_punct("{") {
                None
            } else if self.at_punct("(")
                && matches!(self.peek_second_kind(), Some(TokenKind::Identifier(_)))
                && matches!(
                    self.tokens.get(self.pos + 2).map(|t| &t.kind),
                    Some(TokenKind::Punctuation(p)) if p == ")"
                )
            {
                self.bump(); // '('
                let (name, _) = self.take_identifier();
                self.expect_punct(")", "E0110", "expected ')' after the evaluate variable")?;
                Some(name)
            } else {
                self.pos = saved_pos;
                self.diagnostics.truncate(saved_diagnostics);
                return None;
            };
            (Some(ty), var)
        } else {
            self.pos = saved_pos;
            self.diagnostics.truncate(saved_diagnostics);
            return None;
        };
        self.expect_punct("{", "E0106", "expected '{' to open the evaluate block")?;
        let body = self.parse_statements();
        self.expect_punct("}", "E0107", "expected '}' to close the evaluate block")?;
        self.check_evaluate_body(&body);
        let end = self.last_end();
        Some(Expr::Evaluate {
            ty,
            var,
            body,
            span: (start, end),
        })
    }

    /// Whether the current token is a scalar base type keyword (`int`,
    /// `uint`, ...) usable to start the type of an `evaluate` block.
    fn at_scalar_type_keyword(&self) -> bool {
        matches!(
            self.peek_kind(),
            Some(TokenKind::Keyword(k)) if ScalarBase::from_keyword(k).is_some()
        )
    }

    /// 4.17.7: the actions of an `evaluate` block may not include
    /// `return`, `wait` or `sync` — at any depth of the block. Every
    /// occurrence reports `E0123` at the offending action; the parse
    /// continues so one run can surface every problem.
    fn check_evaluate_body(&mut self, statements: &[Stmt]) {
        for statement in statements {
            let offending = match statement {
                Stmt::Return { .. } => Some("return"),
                Stmt::Wait { .. } | Stmt::WaitTemporal { .. } => Some("wait"),
                Stmt::Sync { .. } => Some("sync"),
                _ => None,
            };
            if let Some(action) = offending {
                let span = statement.span();
                self.diagnostics.push(Diagnostic::new(
                    "E0123",
                    format!("'{action}' is not allowed in an evaluate block (clause 4.17.7)"),
                    span.0,
                    span.1,
                ));
            }
            match statement {
                Stmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    self.check_evaluate_body(then_body);
                    if let Some(else_body) = else_body {
                        self.check_evaluate_body(else_body);
                    }
                }
                Stmt::While { body, .. }
                | Stmt::RepeatUntil { body, .. }
                | Stmt::ForEach { body, .. }
                | Stmt::ForTo { body, .. } => self.check_evaluate_body(body),
                Stmt::Case { arms, default, .. } => {
                    for (_, body) in arms {
                        self.check_evaluate_body(body);
                    }
                    if let Some(default) = default {
                        self.check_evaluate_body(default);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The dotted path of an identifier/member-access chain, for naming
/// cover groups by their sampling event.
fn render_expr_path(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Ident { name, .. } => Some(name.clone()),
        Expr::MemberAccess { object, name, .. } => {
            let mut prefix = render_expr_path(object)?;
            prefix.push('.');
            prefix.push_str(name);
            Some(prefix)
        }
        _ => None,
    }
}

/// Parse one standalone temporal expression (clause 12) — the grammar
/// `expect`/`assume` members use. A tool for tests and future `wait`
/// integration; returns the first diagnostic's text on failure.
pub fn parse_temporal_expression(source: &str) -> Result<crate::ast::TemporalExpr, String> {
    let tokens = match lexer::tokenize(source) {
        Ok(tokens) => tokens,
        Err(err) => return Err(err.message.to_owned()),
    };
    let eof = tokens.last().map(|t| t.end).unwrap_or(Position {
        byte: source.len(),
        line: 1,
        column: 1,
    });
    let mut parser = Parser::new(tokens, eof);
    let te = parser.parse_temporal_expr().ok_or_else(|| {
        parser
            .diagnostics
            .first()
            .map(|d| d.render())
            .unwrap_or_else(|| "expected a temporal expression".to_owned())
    })?;
    // A recovered expression (the `delay`/`exec` placeholders) still
    // failed to parse.
    if let Some(diagnostic) = parser.diagnostics.first() {
        return Err(diagnostic.render());
    }
    if parser.peek().is_some() {
        parser.error_here("E0120", "unexpected token after the temporal expression");
        return Err(parser
            .diagnostics
            .last()
            .map(|d| d.render())
            .unwrap_or_default());
    }
    Ok(te)
}

/// Parse a recorded expression without discarding its source spans.
pub(crate) fn parse_expression_tokens(
    tokens: &[Token],
) -> Result<Expr, crate::diagnostic::Diagnostic> {
    let eof = tokens.last().map(|token| token.end).unwrap_or(Position {
        byte: 0,
        line: 1,
        column: 1,
    });
    let mut parser = Parser::new(tokens.to_vec(), eof);
    let expr = parser.parse_expr();
    if parser.peek().is_some() {
        parser.error_here("E0224", "unexpected token in coverage option expression");
    }
    if let Some(diagnostic) = parser.diagnostics.into_iter().next() {
        return Err(diagnostic);
    }
    expr.ok_or_else(|| {
        crate::diagnostic::Diagnostic::new(
            "E0224",
            "expected a coverage option expression",
            eof,
            eof,
        )
    })
}

/// Parse a recorded expression, keeping every diagnostic and the
/// expression parsed despite them (the parser recovers from some
/// errors, such as `E0123`, without losing the expression).
pub(crate) fn parse_expression_tokens_lenient(
    tokens: &[Token],
) -> (Option<Expr>, Vec<crate::diagnostic::Diagnostic>) {
    let eof = tokens.last().map(|token| token.end).unwrap_or(Position {
        byte: 0,
        line: 1,
        column: 1,
    });
    let mut parser = Parser::new(tokens.to_vec(), eof);
    let expr = parser.parse_expr();
    (expr, parser.diagnostics)
}

/// Recover the element type carried by a runtime list.
pub(crate) fn parse_type_text(source: &str) -> Option<TypeExpr> {
    let tokens = lexer::tokenize(source).ok()?;
    let eof = tokens.last()?.end;
    let mut parser = Parser::new(tokens, eof);
    let ty = parser.parse_type()?;
    (parser.peek().is_none() && parser.diagnostics.is_empty()).then_some(ty)
}
