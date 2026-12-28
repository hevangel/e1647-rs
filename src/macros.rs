//! The macro engine (clause 15): match-expression parsing (15.4),
//! simple-macro expansion (15.5/15.6) and computed-macro evaluation
//! (15.3) as a pre-pass over the token stream.
//!
//! A macro definition (`define <name'category> "pattern" as [computed]
//! { body };`) associates a new production with the non-terminal named
//! by its category. This module compiles the recorded pattern strings
//! into a term tree (15.4: escaped literal terminals, `<[tag']type>`
//! non-terminals, `[ ]` option, `( )` grouping, `|` alternation),
//! matches token sequences against them with backtracking (15.5.2's
//! recursive-descent reading), and expands the body: a simple macro's
//! body splices the matched subsequence at the parameter references
//! (15.6: "the expansion segment is taken literally, except for
//! occurrences of syntactic parameters"); a computed macro's body is
//! evaluated at match time by a restricted parse-time interpreter
//! (15.3: "the block of actions is treated as the body of a method
//! that returns a string") and the returned string tokenizes into the
//! expansion.
//!
//! The pass runs before the parser reads the token stream, so
//! `MIN_VALUE(addr_t)`-style invocation sites anywhere in ordinary
//! code become their body text and parse like any other code. Later
//! definitions have higher priority (15.5.1); the first macro whose
//! whole pattern matches wins, and a computed definition that declines
//! (a `reject_match()` action, an unevaluable body, or an illegal
//! result) falls through to the next lower-priority definition — the
//! type-min-max corpus's define-as-computed/define-as pair relies on
//! that order.
//!
//! The documented matcher (implementation decisions where the clause
//! text is not reproduced here):
//! - Literals: pattern text between non-terminals is split into tokens
//!   by the source lexer; whitespace only separates tokens, so the `[ ]`
//!   optional-space form is vacuous and `a==b` equals `a == b`. A
//!   pattern must begin with a literal (E0524).
//! - Match elements: `<[tag']kind>` captures a non-empty,
//!   bracket-balanced token run bounded by a depth-0 `;` or closing
//!   bracket (and `,` except in a comma repetition). The supported
//!   categories are `name`, `num`, `string`, `exp`, `type`, `action`,
//!   `block`, `statement` and `struct_member`.
//! - Repetition: `<kind,...>` is one or more comma-separated items,
//!   `<kinds>` (plural of a category) one or more adjacent items: the
//!   run must split into items the category accepts.
//! - Captures: elements are numbered `$1`..`$27` in textual order,
//!   including those inside options and alternatives (an unmatched one
//!   is empty); more than 27 is E0521, an out-of-range `$n` in a
//!   simple body E0523. Computed bodies see `$n` as string variables.
//! - Ambiguity: left to right; longest run first for a non-terminal;
//!   alternatives in written order with the rest of the pattern as the
//!   continuation; an option prefers matching. The first complete match
//!   wins; the search is bounded and exhaustion is E0522.
//! - Category grammars: `name`, `num` and `string` are one identifier
//!   (or keyword) / numeric / string token. `exp`, `type`, `action`,
//!   `statement` and `struct_member` items must parse with the repo's
//!   parser in the category's position (`grammar_accepts`). A `block`
//!   item is one `{ ... }` group whose contents parse as an action
//!   sequence (possibly empty). A candidate run that does not parse is
//!   shortened like any other failed match.
//! - Nested invocations: an item holding the leading literal of a
//!   defined macro is expanded first (with the same macros and search
//!   budget) and the expansion is what the grammar judges. The capture
//!   itself keeps the unexpanded tokens. Nesting depth and expansion
//!   size are bounded; exceeding either is E0522.
//! - Unsupported categories: `file`, `cmd` and any other category name
//!   are a deliberate non-goal (no lawful source available to this
//!   repository defines their grammar); using one is E0821 and the
//!   macro is inert.
//! - The category in the definition header (`<name'category>`) does not
//!   restrict where an invocation is expanded: the pass runs on tokens
//!   before parsing, and the parser judges the expanded program.
//! - Group repetition `( ... )*` is a deliberate non-goal (no lawful
//!   source defines it); an adjacent `)*`/`)+`/`)?` is E0820 and the
//!   macro is inert. Repetition is `<kind,...>` or a plural kind.
//! - Unreadable patterns are E0520 and the macro is inert.
//!
//! Remaining limits: the computed-body interpreter reads only a
//! restricted statement subset (see `evaluate_computed_body`); bodies
//! outside it decline.

use std::collections::HashMap;

use crate::lexer::{Token, TokenKind};

/// How many items a non-terminal consumes (15.4 repetition).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    /// `<kind>`: exactly one item.
    One,
    /// `<kind,...>`: one or more items separated by commas.
    Commas,
    /// `<kinds>` (plural of a known category): one or more items, no
    /// separator.
    Plural,
}

/// One term of a compiled match expression (15.4).
#[derive(Debug, Clone, PartialEq, Eq)]
enum MatchTerm {
    /// A literal terminal: matches one token whose whole text equals
    /// it. A pattern's literal text is split into tokens with the
    /// source lexer, so multi-token literals (`a==b`, `foo bar`) match
    /// the same token sequence the source lexes to.
    Literal(String),
    /// `<[tag']kind>` — a syntactic argument (15.4.2) that consumes a
    /// subsequence of tokens by backtracking. `slot` is its 0-based
    /// position among all non-terminals of the pattern in textual
    /// order (`$1` is slot 0).
    NonTerminal {
        tag: Option<String>,
        kind: String,
        repeat: Repeat,
        slot: usize,
    },
    /// `[ ... ]` (optional) or `( ... )` (grouping) with `|`
    /// alternatives (15.4.3); an option succeeds even when nothing
    /// matches.
    Alternatives {
        optional: bool,
        branches: Vec<Vec<MatchTerm>>,
    },
}

/// The most match elements a pattern may carry: `$1` .. `$27`.
const MAX_CAPTURES: usize = 27;

/// The category names a plural form (`<kinds>`) is recognized for.
/// `file` and `cmd` are listed so that they, and their plurals, are
/// reported by name in E0821.
const KNOWN_CATEGORIES: &[&str] = &[
    "name",
    "num",
    "exp",
    "type",
    "action",
    "block",
    "file",
    "statement",
    "struct_member",
    "cmd",
    "string",
];

/// Categories with no lawful grammar (E0821).
const UNDEFINED_CATEGORIES: &[&str] = &["file", "cmd"];

/// Match steps allowed for one invocation attempt.
const MATCH_BUDGET: u32 = 10_000;

/// How deeply nested invocations are expanded to validate a capture.
const MAX_NESTING: u32 = 16;

/// The most tokens a capture may expand to while being validated.
const MAX_CAPTURE_EXPANSION: usize = 4096;

/// The state of one bounded match search.
#[derive(Default)]
struct Search {
    budget: u32,
    exhausted: bool,
    /// Nested-capture expansion depth; 0 at an invocation site.
    depth: u32,
}

impl Search {
    /// Spend one step; `false` (and `exhausted`) when none is left.
    fn step(&mut self) -> bool {
        if self.budget == 0 {
            self.exhausted = true;
            return false;
        }
        self.budget -= 1;
        true
    }
}

/// One scanned definition: the compiled pattern and the body tokens.
struct ScannedMacro {
    terms: Vec<MatchTerm>,
    /// `(tag, kind)` per capture slot, in `$n` order.
    slots: Vec<(Option<String>, String)>,
    computed: bool,
    body: Vec<Token>,
}

/// A macro-pass diagnostic (E0520 and up), positioned on a token.
pub struct MacroDiagnostic {
    pub code: &'static str,
    pub message: String,
    pub start: crate::lexer::Position,
    pub end: crate::lexer::Position,
}

/// Compile a recorded pattern string into terms and the capture slot
/// table. `Err` carries the diagnostic code and message for a pattern
/// this compiler cannot read (the macro is then inert).
#[allow(clippy::type_complexity)]
fn compile_pattern(
    pattern: &str,
) -> Result<(Vec<MatchTerm>, Vec<(Option<String>, String)>), (&'static str, String)> {
    let unreadable = || {
        (
            "E0520",
            format!(
                "unreadable match expression \"{pattern}\" (unbalanced bracket, stray `>`/`|`, or an empty `<>`)"
            ),
        )
    };
    let characters: Vec<char> = pattern.chars().collect();
    if has_group_repetition(&characters) {
        return Err((
            "E0820",
            format!(
                "group repetition `( ... )*`, `( ... )+` or `( ... )?` in match expression \"{pattern}\" is not supported: no lawful source defines it; use `<kind,...>` or a plural kind, or separate the literal with whitespace"
            ),
        ));
    }
    let mut cursor = 0usize;
    let mut terms = parse_terms(&characters, &mut cursor, true).ok_or_else(unreadable)?;
    if cursor != characters.len() {
        return Err(unreadable());
    }
    let mut slots = Vec::new();
    assign_slots(&mut terms, &mut slots);
    if slots.len() > MAX_CAPTURES {
        return Err((
            "E0521",
            format!(
                "match expression has {} match elements; at most {MAX_CAPTURES} (`$1`..`$27`) are addressable",
                slots.len()
            ),
        ));
    }
    if let Some((_, kind)) = slots.iter().find(|(_, kind)| {
        !KNOWN_CATEGORIES.contains(&kind.as_str()) || UNDEFINED_CATEGORIES.contains(&kind.as_str())
    }) {
        return Err((
            "E0821",
            format!(
                "syntactic category `{kind}` in match expression \"{pattern}\" is not supported: no lawful source available here defines its grammar; use name, num, string, exp, type, action, block, statement or struct_member"
            ),
        ));
    }
    if !matches!(terms.first(), Some(MatchTerm::Literal(_))) {
        return Err((
            "E0524",
            "a match expression must begin with a literal terminal".to_owned(),
        ));
    }
    Ok((terms, slots))
}

/// Whether an unescaped `)` is immediately followed by `*`, `+` or `?`
/// and then whitespace, a closing bracket or the end (the shape of a
/// regular-expression style group repetition). A `*` or `+` separated
/// from the group by whitespace stays an ordinary literal terminal.
fn has_group_repetition(characters: &[char]) -> bool {
    let mut index = 0;
    while index < characters.len() {
        match characters[index] {
            '\\' => index += 1,
            ')' if matches!(characters.get(index + 1), Some('*' | '+' | '?'))
                && characters
                    .get(index + 2)
                    .is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ']')) =>
            {
                return true;
            }
            _ => {}
        }
        index += 1;
    }
    false
}

/// Number the non-terminals in textual order (the `$n` order).
fn assign_slots(terms: &mut [MatchTerm], slots: &mut Vec<(Option<String>, String)>) {
    for term in terms {
        match term {
            MatchTerm::Literal(_) => {}
            MatchTerm::NonTerminal {
                tag, kind, slot, ..
            } => {
                *slot = slots.len();
                slots.push((tag.clone(), kind.clone()));
            }
            MatchTerm::Alternatives { branches, .. } => {
                for branch in branches {
                    assign_slots(branch, slots);
                }
            }
        }
    }
}

/// Parse terms until the closing bracket of the current nesting level
/// (`top` = the whole string).
fn parse_terms(characters: &[char], cursor: &mut usize, top: bool) -> Option<Vec<MatchTerm>> {
    let mut terms = Vec::new();
    let mut literal = String::new();
    while *cursor < characters.len() {
        let character = characters[*cursor];
        match character {
            '\\' if *cursor + 1 < characters.len() => {
                // An escaped character is a standalone literal terminal
                // (it lexes as its own punctuation token — `\(` is the
                // token `(`, never part of a longer word).
                push_literal(&mut literal, &mut terms);
                literal.push(characters[*cursor + 1]);
                push_literal(&mut literal, &mut terms);
                *cursor += 2;
            }
            '[' | '(' => {
                push_literal(&mut literal, &mut terms);
                let close = if character == '[' { ']' } else { ')' };
                *cursor += 1;
                let branches = parse_alternatives(characters, cursor, close)?;
                if *cursor >= characters.len() || characters[*cursor] != close {
                    return None;
                }
                *cursor += 1;
                terms.push(MatchTerm::Alternatives {
                    optional: character == '[',
                    branches,
                });
            }
            ']' | ')' if !top => {
                push_literal(&mut literal, &mut terms);
                return Some(terms);
            }
            ']' | ')' | '>' | '|' => return None,
            '<' => {
                push_literal(&mut literal, &mut terms);
                let term = parse_non_terminal(characters, cursor)?;
                terms.push(term);
            }
            _ => {
                literal.push(character);
                *cursor += 1;
            }
        }
    }
    if top {
        push_literal(&mut literal, &mut terms);
        Some(terms)
    } else {
        None
    }
}

/// Parse `alt | alt | alt` until the given closing bracket (not
/// consumed).
fn parse_alternatives(
    characters: &[char],
    cursor: &mut usize,
    close: char,
) -> Option<Vec<Vec<MatchTerm>>> {
    let mut branches = Vec::new();
    let mut current = Vec::new();
    let mut literal = String::new();
    while *cursor < characters.len() {
        let character = characters[*cursor];
        match character {
            c if c == close => {
                push_literal(&mut literal, &mut current);
                if !current.is_empty() {
                    branches.push(current);
                }
                return Some(branches);
            }
            '|' => {
                push_literal(&mut literal, &mut current);
                branches.push(std::mem::take(&mut current));
                *cursor += 1;
            }
            '\\' if *cursor + 1 < characters.len() => {
                // Escaped characters stand alone (see parse_terms).
                push_literal(&mut literal, &mut current);
                literal.push(characters[*cursor + 1]);
                push_literal(&mut literal, &mut current);
                *cursor += 2;
            }
            '<' => {
                push_literal(&mut literal, &mut current);
                let term = parse_non_terminal(characters, cursor)?;
                current.push(term);
            }
            '[' | '(' => {
                push_literal(&mut literal, &mut current);
                let inner_close = if character == '[' { ']' } else { ')' };
                *cursor += 1;
                let nested = parse_alternatives(characters, cursor, inner_close)?;
                if *cursor >= characters.len() || characters[*cursor] != inner_close {
                    return None;
                }
                *cursor += 1;
                current.push(MatchTerm::Alternatives {
                    optional: character == '[',
                    branches: nested,
                });
            }
            _ => {
                literal.push(character);
                *cursor += 1;
            }
        }
    }
    None
}

fn push_literal(literal: &mut String, terms: &mut Vec<MatchTerm>) {
    if literal.is_empty() {
        return;
    }
    let text = std::mem::take(literal);
    // One documented literal rule: the text is split into tokens by the
    // source lexer, so whitespace in a pattern only separates tokens
    // (whitespace-only text yields none: the `[ ]` spelling is
    // vacuous). Text the lexer rejects stays one verbatim terminal.
    match crate::lexer::tokenize(&text) {
        Ok(tokens) => {
            for token in &tokens {
                terms.push(MatchTerm::Literal(token_text(token).to_owned()));
            }
        }
        Err(_) => {
            if text.chars().any(|c| !c.is_whitespace()) {
                terms.push(MatchTerm::Literal(text.trim().to_owned()));
            }
        }
    }
}

/// Parse `<[tag']kind>` at `cursor['<']` (15.6(a); the plural `<...s>`
/// / `<..., ...>` forms match as one non-terminal in this subset).
fn parse_non_terminal(characters: &[char], cursor: &mut usize) -> Option<MatchTerm> {
    *cursor += 1; // '<'
    let mut inner = String::new();
    while *cursor < characters.len() && characters[*cursor] != '>' {
        inner.push(characters[*cursor]);
        *cursor += 1;
    }
    if *cursor >= characters.len() {
        return None;
    }
    *cursor += 1; // '>'
    let inner = inner.trim();
    let (inner, comma_repeat) = match inner
        .strip_suffix(", ...")
        .or_else(|| inner.strip_suffix(",..."))
    {
        Some(stripped) => (stripped.trim_end(), true),
        None => (inner, false),
    };
    let (tag, kind) = match inner.split_once('\'') {
        Some((tag, kind)) => (Some(tag.trim().to_owned()), kind.trim().to_owned()),
        None => (None, inner.to_owned()),
    };
    let (kind, repeat) = if comma_repeat {
        (kind, Repeat::Commas)
    } else if let Some(singular) = kind
        .strip_suffix('s')
        .filter(|singular| KNOWN_CATEGORIES.contains(singular))
    {
        (singular.to_owned(), Repeat::Plural)
    } else {
        (kind, Repeat::One)
    };
    if kind.is_empty() {
        return None;
    }
    Some(MatchTerm::NonTerminal {
        tag,
        kind,
        repeat,
        slot: 0,
    })
}

/// The text a terminal matches against: a punctuation token its
/// symbol, anything else its raw text.
fn token_text(token: &Token) -> &str {
    match &token.kind {
        TokenKind::Punctuation(symbol) => symbol,
        TokenKind::Identifier(word) | TokenKind::Keyword(word) => word,
        TokenKind::Number(text) | TokenKind::StringLiteral(text) => text,
    }
}

/// Whether `tokens` are brackets-balanced at every prefix (no closer
/// without its opener) and close fully.
fn balanced(tokens: &[Token]) -> bool {
    let mut depth = 0i32;
    for token in tokens {
        match token_text(token) {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

/// Whether one item (a non-empty token run) is legal for `kind`.
/// `name`, `num` and `string` are one-token shapes; the other supported
/// categories are judged by the parser, after expanding any nested
/// invocation the item holds.
fn item_accepts(kind: &str, item: &[Token], macros: &[ScannedMacro], search: &mut Search) -> bool {
    if item.is_empty() || !balanced(item) {
        return false;
    }
    match kind {
        "name" => {
            item.len() == 1
                && matches!(
                    item[0].kind,
                    TokenKind::Identifier(_) | TokenKind::Keyword(_)
                )
        }
        "num" => item.len() == 1 && matches!(item[0].kind, TokenKind::Number(_)),
        "string" => item.len() == 1 && matches!(item[0].kind, TokenKind::StringLiteral(_)),
        _ => {
            let nested = item.iter().any(|token| {
                macros
                    .iter()
                    .any(|m| anchor(&m.terms) == Some(token_text(token)))
            });
            if nested {
                expand_capture(item, macros, search)
                    .is_some_and(|expanded| grammar_accepts(kind, &expanded))
            } else {
                grammar_accepts(kind, item)
            }
        }
    }
}

/// Expand the invocations inside a capture so that its category can be
/// judged. `None` when a nesting or size bound is hit.
fn expand_capture(
    item: &[Token],
    macros: &[ScannedMacro],
    search: &mut Search,
) -> Option<Vec<Token>> {
    if search.depth >= MAX_NESTING {
        search.exhausted = true;
        return None;
    }
    search.depth += 1;
    let mut current = item.to_vec();
    // The same round cap as the whole-file pass.
    for _ in 0..10 {
        let mut output = Vec::with_capacity(current.len());
        let mut position = 0usize;
        let mut changed = false;
        while position < current.len() && output.len() <= MAX_CAPTURE_EXPANSION {
            if let Some((expansion, end)) = expand_at(macros, &current, position, search) {
                output.extend(expansion.tokens);
                position = end;
                changed = true;
            } else {
                output.push(current[position].clone());
                position += 1;
            }
        }
        if output.len() > MAX_CAPTURE_EXPANSION {
            search.exhausted = true;
            search.depth -= 1;
            return None;
        }
        current = output;
        if !changed {
            break;
        }
    }
    search.depth -= 1;
    Some(current)
}

thread_local! {
    /// Memo of category-grammar verdicts, keyed by category and the
    /// rendered item text (the search re-asks the same question often).
    static GRAMMAR_VERDICTS: std::cell::RefCell<HashMap<(String, String), bool>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Category grammar check (LANG-03): the item must be accepted by the
/// repo's own parser in the syntactic position of the category. The
/// item is rendered to text, embedded in the smallest source context
/// where the category is legal and parsed without the cross-declaration
/// checks; any syntax diagnostic rejects it. Capture slicing stays
/// token-based; this only decides whether a candidate run is legal.
fn grammar_accepts(kind: &str, item: &[Token]) -> bool {
    if item.is_empty() || !balanced(item) || (kind == "block" && !is_brace_group(item)) {
        return false;
    }
    let text = render_tokens_text(item);
    let key = (kind.to_owned(), text);
    if let Some(verdict) = GRAMMAR_VERDICTS.with(|memo| memo.borrow().get(&key).copied()) {
        return verdict;
    }
    let text = &key.1;
    let source = match kind {
        "exp" => format!("struct __m {{ m() is {{ var __v := {text}; }}; }};"),
        "type" => format!("struct __m {{ __f : {text}; }};"),
        "action" => format!("struct __m {{ m() is {{ {text}; }}; }};"),
        "block" => format!("struct __m {{ m() is {text}; }};"),
        "struct_member" => format!("struct __m {{ {text}; }};"),
        _ => format!("{text};"),
    };
    let verdict = crate::parser::parse_unchecked(&source)
        .diagnostics
        .is_empty();
    GRAMMAR_VERDICTS.with(|memo| memo.borrow_mut().insert(key, verdict));
    verdict
}

/// Whether the run is exactly one `{ ... }` group (not `{a} {b}`).
fn is_brace_group(item: &[Token]) -> bool {
    let mut depth = 0i32;
    for (index, token) in item.iter().enumerate() {
        match token_text(token) {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return index > 0 && index + 1 == item.len();
        }
    }
    false
}

/// Whether the whole token run is a legal capture for the repetition
/// form and category.
fn capture_accepts(
    kind: &str,
    repeat: Repeat,
    run: &[Token],
    macros: &[ScannedMacro],
    search: &mut Search,
) -> bool {
    match repeat {
        Repeat::One => item_accepts(kind, run, macros, search),
        Repeat::Commas => {
            let mut depth = 0i32;
            let mut item_start = 0usize;
            for (index, token) in run.iter().enumerate() {
                match token_text(token) {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    "," if depth == 0 => {
                        if !item_accepts(kind, &run[item_start..index], macros, search) {
                            return false;
                        }
                        item_start = index + 1;
                    }
                    _ => {}
                }
            }
            item_accepts(kind, &run[item_start..], macros, search)
        }
        Repeat::Plural => splits_into_items(kind, run, macros, search),
    }
}

/// Whether the run is a concatenation of one or more items of `kind`.
fn splits_into_items(
    kind: &str,
    run: &[Token],
    macros: &[ScannedMacro],
    search: &mut Search,
) -> bool {
    // `reachable[n]`: the first `n` tokens split into items.
    let mut reachable = vec![false; run.len() + 1];
    reachable[0] = true;
    for end in 1..=run.len() {
        for start in (0..end).rev() {
            if !reachable[start] {
                continue;
            }
            if !search.step() {
                return false;
            }
            if item_accepts(kind, &run[start..end], macros, search) {
                reachable[end] = true;
                break;
            }
        }
    }
    !run.is_empty() && reachable[run.len()]
}

/// Match `terms` against the tokens from `cursor`; on success advance
/// `cursor` past the match and record each non-terminal's submatch in
/// its capture slot (15.6: "their actual values are the corresponding
/// string part of the input text").
///
/// The documented backtracking/ambiguity rule: terms match left to
/// right; a non-terminal prefers the LONGEST run its category accepts
/// and gives back one token at a time; alternatives are tried in
/// written order, each with the rest of the pattern as its
/// continuation; an option prefers matching to being skipped. The first
/// complete match in that order wins. `search` bounds the work; when
/// it runs out the attempt fails and `search.exhausted` is set.
fn match_terms(
    terms: &[MatchTerm],
    tokens: &[Token],
    cursor: &mut usize,
    slots: &mut Vec<Option<Vec<Token>>>,
    search: &mut Search,
    macros: &[ScannedMacro],
) -> bool {
    if !search.step() {
        return false;
    }
    let Some((first, rest)) = terms.split_first() else {
        return true; // the empty production
    };
    match first {
        MatchTerm::Literal(text) => {
            let Some(token) = tokens.get(*cursor) else {
                return false;
            };
            if token_text(token) == text {
                *cursor += 1;
                match_terms(rest, tokens, cursor, slots, search, macros)
            } else {
                false
            }
        }
        MatchTerm::NonTerminal {
            kind, repeat, slot, ..
        } => {
            // The bounded end: scan forward tracking bracket depth, and
            // stop before a depth-0 closing bracket or separator (a `,`
            // ends a single item but not a comma repetition; `;` always
            // ends it).
            let start = *cursor;
            let mut depth = 0i32;
            let mut bounded = start;
            while bounded < tokens.len() {
                let text = token_text(&tokens[bounded]);
                match text {
                    "(" | "[" | "{" => {
                        depth += 1;
                        bounded += 1;
                    }
                    ")" | "]" | "}" => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                        bounded += 1;
                    }
                    ";" if depth == 0 => break,
                    "," if depth == 0 && *repeat != Repeat::Commas => break,
                    _ => bounded += 1,
                }
            }
            let mut end = bounded;
            while end > start {
                if !search.step() {
                    return false;
                }
                let run = &tokens[start..end];
                if capture_accepts(kind, *repeat, run, macros, search) {
                    let saved_slots = slots.clone();
                    slots[*slot] = Some(tokens[start..end].to_vec());
                    *cursor = end;
                    if match_terms(rest, tokens, cursor, slots, search, macros) {
                        return true;
                    }
                    *slots = saved_slots;
                    if search.exhausted {
                        return false;
                    }
                }
                end -= 1;
            }
            *cursor = start;
            false
        }
        MatchTerm::Alternatives { optional, branches } => {
            for branch in branches {
                let saved = *cursor;
                let saved_slots = slots.clone();
                let mut sequence = branch.clone();
                sequence.extend_from_slice(rest);
                if match_terms(&sequence, tokens, cursor, slots, search, macros) {
                    return true;
                }
                *cursor = saved;
                *slots = saved_slots;
                if search.exhausted {
                    return false;
                }
            }
            if *optional {
                match_terms(rest, tokens, cursor, slots, search, macros)
            } else {
                false
            }
        }
    }
}

/// One macro invocation expanded: the substituted body tokens.
struct Expansion {
    tokens: Vec<Token>,
}

/// The anchor a macro's pattern starts with (E0524 guarantees a
/// literal first term for every compiled pattern).
fn anchor(terms: &[MatchTerm]) -> Option<&str> {
    match terms.first()? {
        MatchTerm::Literal(text) => Some(text),
        _ => None,
    }
}

/// Try the macros at `position` (later definitions first, 15.5.1's
/// priority) and render the expansion with the matched parameters.
/// Returns the expansion and the position after the matched span. A
/// computed definition that declines (see `evaluate_computed_body`)
/// falls through to the next lower-priority definition, per 15.5.2's
/// "backtracking proceeds further". `search.exhausted` is set when a
/// match attempt hit its search budget.
fn expand_at(
    macros: &[ScannedMacro],
    tokens: &[Token],
    position: usize,
    search: &mut Search,
) -> Option<(Expansion, usize)> {
    for scanned in macros.iter().rev() {
        let Some(anchor) = anchor(&scanned.terms) else {
            continue;
        };
        let token = tokens.get(position)?;
        if token_text(token) != anchor {
            continue;
        }
        let mut cursor = position;
        let mut slots: Vec<Option<Vec<Token>>> = vec![None; scanned.slots.len()];
        // A nested attempt spends the enclosing invocation's budget.
        if search.depth == 0 {
            search.budget = MATCH_BUDGET;
        }
        if !match_terms(
            &scanned.terms,
            tokens,
            &mut cursor,
            &mut slots,
            search,
            macros,
        ) {
            continue;
        }
        // Parameters in `$n` order; an option that did not match leaves
        // its elements empty.
        let parameters: Vec<(Option<String>, String, Vec<Token>)> = scanned
            .slots
            .iter()
            .zip(slots)
            .map(|((tag, kind), matched)| (tag.clone(), kind.clone(), matched.unwrap_or_default()))
            .collect();
        if scanned.computed {
            let Some(result) = evaluate_computed_body(&scanned.body, &parameters) else {
                // Declined: a `reject_match()` action executed, the body
                // uses a construct the evaluator does not read, or the
                // result is not a legal expansion. The next lower-priority
                // definition (e.g. the file's simple define-as of the same
                // pattern) applies.
                continue;
            };
            let Ok(expansion) = crate::lexer::tokenize(&result) else {
                // 15.3: the returned string must be a legal e construct;
                // one that does not even tokenize declines.
                continue;
            };
            if expansion.is_empty() {
                // A whitespace/comment-only result is not a construct of
                // the category, so decline.
                continue;
            }
            // Note: the expansion's token spans are relative to the
            // returned string, not the original source (generated code).
            return Some((Expansion { tokens: expansion }, cursor));
        }
        return Some((
            Expansion {
                tokens: render_body(&scanned.body, &parameters),
            },
            cursor,
        ));
    }
    None
}

/// The whole pre-pass: find the `define <name'category> "pattern" as
/// [computed] { body };` definitions in the token stream, then replace
/// every invocation site outside the definitions with its expansion.
/// Iterates until nothing changes (a body may invoke another macro),
/// capped.
pub fn expand_macros(tokens: Vec<Token>) -> Vec<Token> {
    expand_macros_with_diagnostics(tokens).0
}

/// `expand_macros` plus the pass's diagnostics (E0520..E0524):
/// definitions whose match expression or body is unsound are reported
/// at their pattern token and stay inert.
pub fn expand_macros_with_diagnostics(tokens: Vec<Token>) -> (Vec<Token>, Vec<MacroDiagnostic>) {
    let (macros, diagnostics) = scan_definitions(&tokens);
    if macros.is_empty() {
        return (tokens, diagnostics);
    }
    let mut exhausted_at: Vec<(crate::lexer::Position, crate::lexer::Position)> = Vec::new();
    let mut current = tokens;
    for _ in 0..10 {
        // Recomputed each iteration: the stream shifts as invocations
        // expand, and a body may itself contain invocations that only
        // become visible after the first round.
        let definition_spans = definition_spans(&current);
        let mut output = Vec::with_capacity(current.len());
        let mut position = 0usize;
        let mut changed = false;
        while position < current.len() {
            if let Some((_, end)) = definition_spans
                .iter()
                .find(|(start, end)| position >= *start && position < *end)
            {
                // Copy the whole definition verbatim (expansion must
                // not rewrite definitions).
                output.extend(current[position..*end].iter().cloned());
                position = *end;
                continue;
            }
            let mut search = Search::default();
            let attempt = expand_at(&macros, &current, position, &mut search);
            if search.exhausted {
                let token = &current[position];
                exhausted_at.push((token.start, token.end));
            }
            if let Some((expansion, end)) = attempt {
                output.extend(expansion.tokens);
                position = end;
                changed = true;
            } else {
                output.push(current[position].clone());
                position += 1;
            }
        }
        current = output;
        if !changed {
            break;
        }
    }
    let mut diagnostics = diagnostics;
    exhausted_at.sort_by_key(|(start, _)| start.byte);
    exhausted_at.dedup();
    for (start, end) in exhausted_at {
        diagnostics.push(MacroDiagnostic {
            code: "E0522",
            message: "macro match search budget exhausted; the invocation is ambiguous or too deeply nested to match".to_owned(),
            start,
            end,
        });
    }
    (current, diagnostics)
}

/// The token-index end of the `define … ;` definition starting at
/// `start['define']`, for the other pre-passes that must copy
/// definitions verbatim. `None` when the shape is not a definition.
pub(crate) fn definition_end_at(tokens: &[Token], start: usize) -> Option<usize> {
    scan_one_definition(tokens, start).map(|definition| definition.end)
}

/// Scan for the definition token shape: `define` `<` name [`'` category]
/// `>` "pattern" `as` [computed] `{` body `}` `;`.
fn scan_definitions(tokens: &[Token]) -> (Vec<ScannedMacro>, Vec<MacroDiagnostic>) {
    let mut macros = Vec::new();
    let mut diagnostics = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        if !matches!(&tokens[index].kind, TokenKind::Keyword(word) if word == "define") {
            index += 1;
            continue;
        }
        let Some(scanned) = scan_one_definition(tokens, index) else {
            index += 1;
            continue;
        };
        index = scanned.end;
        let pattern_token = &tokens[scanned.pattern_index];
        match compile_pattern(&scanned.pattern) {
            Ok((terms, slots)) => {
                let before = diagnostics.len();
                if !scanned.computed {
                    // 15.6: `$n` in a simple body names the n-th match
                    // element; out of range is an error (computed
                    // bodies are code, where `$n` may also be a string
                    // capture, so they are not checked).
                    for token in &scanned.body {
                        if let TokenKind::Identifier(word) = &token.kind
                            && let Some(number) = dollar_index(word)
                            && (number == 0 || number > slots.len())
                        {
                            diagnostics.push(MacroDiagnostic {
                                code: "E0523",
                                message: format!(
                                    "`{word}` refers to a match element the pattern does not have ({} defined)",
                                    slots.len()
                                ),
                                start: token.start,
                                end: token.end,
                            });
                        }
                    }
                }
                if diagnostics.len() == before {
                    macros.push(ScannedMacro {
                        terms,
                        slots,
                        computed: scanned.computed,
                        body: scanned.body,
                    });
                }
            }
            Err((code, message)) => diagnostics.push(MacroDiagnostic {
                code,
                message,
                start: pattern_token.start,
                end: pattern_token.end,
            }),
        }
    }
    (macros, diagnostics)
}

/// `$n` capture reference: the number, when the text is `$` + digits.
fn dollar_index(word: &str) -> Option<usize> {
    let digits = word.strip_prefix('$')?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

struct ScannedDefinition {
    pattern: String,
    pattern_index: usize,
    computed: bool,
    body: Vec<Token>,
    end: usize,
}

/// The token kind at `index`, or `None` past the end.
fn kind_at(tokens: &[Token], index: usize) -> Option<&TokenKind> {
    tokens.get(index).map(|token| &token.kind)
}

/// Scan one definition starting at `start['define']`.
fn scan_one_definition(tokens: &[Token], start: usize) -> Option<ScannedDefinition> {
    let mut cursor = start + 1;
    if !matches!(kind_at(tokens, cursor)?, TokenKind::Punctuation(p) if p == "<") {
        return None;
    }
    cursor += 1;
    if !matches!(
        kind_at(tokens, cursor)?,
        TokenKind::Identifier(_) | TokenKind::Keyword(_)
    ) {
        return None;
    }
    cursor += 1;
    if matches!(kind_at(tokens, cursor)?, TokenKind::Punctuation(p) if p == "'") {
        cursor += 1;
        if !matches!(kind_at(tokens, cursor)?, TokenKind::Identifier(_)) {
            return None;
        }
        cursor += 1;
    }
    if !matches!(kind_at(tokens, cursor)?, TokenKind::Punctuation(p) if p == ">") {
        return None;
    }
    cursor += 1;
    let TokenKind::StringLiteral(pattern) = kind_at(tokens, cursor)? else {
        return None;
    };
    let pattern = pattern.clone();
    let pattern_index = cursor;
    cursor += 1;
    if !matches!(kind_at(tokens, cursor)?, TokenKind::Keyword(word) if word == "as") {
        return None;
    }
    cursor += 1;
    let computed = matches!(kind_at(tokens, cursor)?, TokenKind::Identifier(w) if w == "computed");
    if computed {
        cursor += 1;
    }
    if !matches!(kind_at(tokens, cursor)?, TokenKind::Punctuation(p) if p == "{") {
        return None;
    }
    cursor += 1;
    let body_start = cursor;
    let mut depth = 1usize;
    while cursor < tokens.len() && depth > 0 {
        match &tokens[cursor].kind {
            TokenKind::Punctuation(p) if p == "{" => depth += 1,
            TokenKind::Punctuation(p) if p == "}" => depth -= 1,
            _ => {}
        }
        cursor += 1;
    }
    if depth != 0 {
        return None;
    }
    // The body's trailing `;` terminates the body segment itself
    // (15.4.6: the semicolon's function is fixed to sequencing inside
    // braces) — it is not part of the expansion; the invocation site
    // carries its own.
    let body_end = cursor - 1;
    let body_trimmed = if body_end > body_start
        && matches!(&tokens[body_end - 1].kind, TokenKind::Punctuation(p) if p == ";")
    {
        body_end - 1
    } else {
        body_end
    };
    let body = tokens[body_start..body_trimmed].to_vec();
    if matches!(kind_at(tokens, cursor)?, TokenKind::Punctuation(p) if p == ";") {
        cursor += 1;
    }
    Some(ScannedDefinition {
        pattern,
        pattern_index,
        computed,
        body,
        end: cursor,
    })
}

/// The token-index spans of the macro definitions (expansion skips
/// them).
fn definition_spans(tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        if !matches!(&tokens[index].kind, TokenKind::Keyword(word) if word == "define") {
            index += 1;
            continue;
        }
        let Some(scanned) = scan_one_definition(tokens, index) else {
            index += 1;
            continue;
        };
        spans.push((index, scanned.end));
        index = scanned.end;
    }
    spans
}

/// Render the body with the parameter references substituted (15.6):
/// a `<` name [`'` category] `>` token sequence in the body becomes
/// the matched subsequence — by tag when the reference carries one,
/// else by the kind when exactly one parameter has it. Unmatched
/// references stay as written.
fn render_body(body: &[Token], parameters: &[(Option<String>, String, Vec<Token>)]) -> Vec<Token> {
    let mut output = Vec::with_capacity(body.len());
    let mut index = 0usize;
    while index < body.len() {
        if let TokenKind::Identifier(word) = &body[index].kind
            && let Some(number) = dollar_index(word)
            && number >= 1
            && let Some((_, _, submatch)) = parameters.get(number - 1)
        {
            output.extend(submatch.iter().cloned());
            index += 1;
            continue;
        }
        let is_open = matches!(&body[index].kind, TokenKind::Punctuation(p) if p == "<");
        if !is_open {
            output.push(body[index].clone());
            index += 1;
            continue;
        }
        // Collect the reference's inner tokens up to the '>'.
        let mut inner = Vec::new();
        let mut scan = index + 1;
        let mut closed = false;
        while scan < body.len() {
            if matches!(&body[scan].kind, TokenKind::Punctuation(p) if p == ">") {
                closed = true;
                break;
            }
            inner.push(&body[scan]);
            scan += 1;
        }
        if !closed {
            output.push(body[index].clone());
            index += 1;
            continue;
        }
        if let Some(submatch) = resolve_reference(&inner, parameters) {
            output.extend(submatch.iter().cloned());
        } else {
            output.extend(body[index..=scan].iter().cloned());
        }
        index = scan + 1;
    }
    output
}

/// Resolve one `<...>` reference against the matched parameters.
fn resolve_reference(
    inner: &[&Token],
    parameters: &[(Option<String>, String, Vec<Token>)],
) -> Option<Vec<Token>> {
    // The reference spells `name`, `name'category`, the plural
    // `names`, or `name, ...`; the singular kind is what the pattern
    // declared.
    let mut joined = String::new();
    for token in inner {
        joined.push_str(token_text(token));
    }
    let joined = joined.strip_suffix(", ...").unwrap_or(&joined);
    let joined = joined.strip_suffix(",...").unwrap_or(joined);
    let (tag, kind) = match joined.split_once('\'') {
        Some((tag, kind)) => (
            Some(tag.to_owned()),
            kind.strip_suffix('s').unwrap_or(kind).to_owned(),
        ),
        None => (None, joined.strip_suffix('s').unwrap_or(joined).to_owned()),
    };
    if let Some(tag) = tag {
        return parameters
            .iter()
            .find(|(parameter_tag, _, _)| parameter_tag.as_deref() == Some(&tag))
            .map(|(_, _, tokens)| tokens.clone());
    }
    let matching: Vec<&(Option<String>, String, Vec<Token>)> = parameters
        .iter()
        .filter(|(_, parameter_kind, _)| *parameter_kind == kind)
        .collect();
    if matching.len() == 1 {
        return Some(matching[0].2.clone());
    }
    None
}

// ---------------------------------------------------------------------------
// Clause 15.3 computed bodies: a restricted parse-time interpreter.
//
// 15.3 treats the block of actions as the body of a method that returns
// a string: either the `result` variable or the `return` action is used,
// and the returned string must be a legal e construct of the same
// category. The body executes at parse time whenever the match
// expression matched, with the syntactic parameters available as string
// variables (15.3/15.6); definitions in the same module cannot be
// presupposed by the computation (15.3), so there are no global or
// method lookups here.
//
// The interpreter reads a restricted statement subset: `var name :=
// expr;` (also `var name = expr;` and `var name: type = expr;`),
// assignments, `if cond { .. } [else { .. }]`, `return expr;`, and
// expression statements (`reject_match();`), `else if` chains and
// boolean `and`/`or`/`not` (also `&&`, `||`, `!`). Expressions are string
// literals, decimal/`0x` integer literals (checked 64-bit arithmetic
// `+ - * / %`, unary `-`; overflow and division by zero fail), `{a; b}`
// list literals with `[i]` indexing, the implicit boolean literals
// TRUE/FALSE, `<...>` parameter references (their matched text as a
// string), variables (locals and parameters by name), `+` string
// concatenation, `==`/`!=` on same-kind values, `< <= > >=` on integers
// or strings, the pure methods `.to_string()` (int, string, bool),
// `.size()` (string, list) and `.is_empty()` (list), parenthesized
// expressions, and calls — of which only `reject_match()` is known.
// There is no implicit conversion: mixing kinds (`"a" + 1`) fails.
//
// Anything else — a call to another routine (`rf_manager`, `out`), any
// other method, an `is a` check, sized/based/real number literals —
// makes the evaluation fail. A failing body, a
// body executing `reject_match()`, a non-string `return`, and an empty
// or lexically illegal result ALL decline the definition: the matcher
// continues with the next lower-priority definition (15.5.1's order), so
// the type-min-max corpus's define-as-computed bodies (which call
// `rf_manager` and reject non-numeric types) yield to the file's simple
// define-as of the same pattern. This is the honest v1 reading: parse
// time has no type objects to reflect on, so a body that branches on
// reflection cannot succeed here.
// ---------------------------------------------------------------------------

/// One statement of the restricted computed-body subset.
#[derive(Debug, Clone)]
enum CompStmt {
    /// `var name := expr;` (or `=`) and plain `name = expr;` — both set
    /// the local string variable.
    Assign { name: String, expr: CompExpr },
    /// `if cond { .. } [else { .. }]` — only a braced `else`.
    If {
        cond: CompExpr,
        then_body: Vec<CompStmt>,
        else_body: Option<Vec<CompStmt>>,
    },
    /// `return expr;` — a bare `return;` parses but fails evaluation
    /// (15.3's method returns a string).
    Return(Option<CompExpr>),
    /// An expression statement, e.g. `reject_match();`.
    Expr(CompExpr),
}

/// One expression of the restricted computed-body subset.
#[derive(Debug, Clone)]
enum CompExpr {
    /// A string literal token's raw value.
    Str(String),
    /// The implicit boolean literals.
    Bool(bool),
    /// A variable: a local, or a syntactic parameter by name (15.3/15.6:
    /// parameters are string variables).
    Var(String),
    /// A decimal or `0x` integer literal.
    Int(i64),
    /// `{ a; b; c }` list literal.
    List(Vec<CompExpr>),
    /// Binary arithmetic or ordering: `+` (also string concatenation),
    /// `-`, `*`, `/`, `%`, `<`, `<=`, `>`, `>=`.
    Binary(BinOp, Box<CompExpr>, Box<CompExpr>),
    /// Unary minus on an integer.
    Negate(Box<CompExpr>),
    /// `target[index]` on a list.
    Index(Box<CompExpr>, Box<CompExpr>),
    /// `target.method()` for the pure methods `to_string`, `size` and
    /// `is_empty`.
    Method(Box<CompExpr>, String),
    /// `==` / `!=` on two same-kind values.
    Equal(Box<CompExpr>, Box<CompExpr>),
    NotEqual(Box<CompExpr>, Box<CompExpr>),
    /// `and` / `&&`, `or` / `||` (short-circuit) and `not` / `!` on booleans.
    And(Box<CompExpr>, Box<CompExpr>),
    Or(Box<CompExpr>, Box<CompExpr>),
    Not(Box<CompExpr>),
    /// A call; only `reject_match()` with no arguments is known.
    Call {
        name: String,
        args: Vec<CompExpr>,
    },
}

/// Binary operators of the computed-body subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Lt,
    Le,
    Gt,
    Ge,
}

/// An evaluated value: strings, 64-bit integers (checked arithmetic;
/// overflow and division by zero fail the evaluation), booleans and
/// lists of values.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CompValue {
    Str(String),
    Int(i64),
    Bool(bool),
    List(Vec<CompValue>),
}

/// Why a definition declined. `Reject` is the standard's mechanism (a
/// `reject_match()` action executed); `Error` is any other evaluation
/// failure. Both decline the definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompFail {
    Reject,
    Error,
}

/// Control flow out of a statement block.
#[derive(Debug, Clone, PartialEq, Eq)]
enum CompFlow {
    Next,
    Return(String),
}

/// The text a matched subsequence renders to when a computed body reads
/// it as a string. Tokens are joined with single spaces: tokenization
/// ignores whitespace, so the text re-tokenizes to the same tokens, and
/// the spaces keep adjacent `-`/`/` punctuation from forming a comment.
/// String literals are re-quoted (their stored value keeps escapes).
pub(crate) fn render_tokens_text(tokens: &[Token]) -> String {
    let parts: Vec<String> = tokens
        .iter()
        .map(|token| match &token.kind {
            TokenKind::Punctuation(symbol) => symbol.clone(),
            TokenKind::Identifier(word) | TokenKind::Keyword(word) => word.clone(),
            TokenKind::Number(text) => text.clone(),
            TokenKind::StringLiteral(value) => format!("\"{value}\""),
        })
        .collect();
    parts.join(" ")
}

/// Evaluate a computed body over the matched parameters; `None` means
/// the definition declines. The body must parse wholly into the
/// restricted subset; on success the returned string is the expansion
/// text.
fn evaluate_computed_body(
    body: &[Token],
    parameters: &[(Option<String>, String, Vec<Token>)],
) -> Option<String> {
    let mut parser = CompParser {
        tokens: body,
        parameters,
        cursor: 0,
    };
    let stmts = parser.parse_statement_list(true).ok()?;
    if parser.cursor != body.len() {
        return None;
    }
    let mut env = HashMap::new();
    for (index, (_, _, tokens)) in parameters.iter().enumerate() {
        env.insert(
            format!("${}", index + 1),
            CompValue::Str(render_tokens_text(tokens)),
        );
    }
    // Parameters as string variables: by tag always; by non-terminal
    // kind only when unique (15.6(a): otherwise the reference is
    // undefined). Locals later shadow them by plain assignment.
    for (tag, _, tokens) in parameters {
        if let Some(tag) = tag {
            env.insert(tag.clone(), CompValue::Str(render_tokens_text(tokens)));
        }
    }
    for (_, kind, tokens) in parameters {
        if parameters
            .iter()
            .filter(|(parameter_tag, parameter_kind, _)| {
                parameter_tag.is_none() && parameter_kind == kind
            })
            .count()
            == 1
        {
            env.entry(kind.clone())
                .or_insert_with(|| CompValue::Str(render_tokens_text(tokens)));
        }
    }
    let result = match exec_statements(&stmts, &mut env) {
        Ok(CompFlow::Return(text)) => Some(text),
        // Falling off the end: the `result` variable is the return value
        // (15.3). A body that assigned neither declines.
        Ok(CompFlow::Next) => match env.get("result") {
            Some(CompValue::Str(text)) => Some(text.clone()),
            _ => None,
        },
        Err(_) => None,
    };
    // An empty string is not a legal construct of the category (15.3).
    result.filter(|text| !text.is_empty())
}

fn exec_statements(
    stmts: &[CompStmt],
    env: &mut HashMap<String, CompValue>,
) -> Result<CompFlow, CompFail> {
    for stmt in stmts {
        match stmt {
            CompStmt::Assign { name, expr } => {
                let value = eval_expr(expr, env)?;
                env.insert(name.clone(), value);
            }
            CompStmt::If {
                cond,
                then_body,
                else_body,
            } => match eval_expr(cond, env)? {
                CompValue::Bool(taken) => {
                    let branch: &[CompStmt] = if taken {
                        then_body
                    } else {
                        else_body.as_deref().unwrap_or(&[])
                    };
                    if let CompFlow::Return(text) = exec_statements(branch, env)? {
                        return Ok(CompFlow::Return(text));
                    }
                }
                _ => return Err(CompFail::Error),
            },
            CompStmt::Return(Some(expr)) => match eval_expr(expr, env)? {
                CompValue::Str(text) => return Ok(CompFlow::Return(text)),
                _ => return Err(CompFail::Error),
            },
            CompStmt::Return(None) => return Err(CompFail::Error),
            CompStmt::Expr(expr) => {
                eval_expr(expr, env)?;
            }
        }
    }
    Ok(CompFlow::Next)
}

fn eval_expr(expr: &CompExpr, env: &HashMap<String, CompValue>) -> Result<CompValue, CompFail> {
    match expr {
        CompExpr::Str(text) => Ok(CompValue::Str(text.clone())),
        CompExpr::Bool(value) => Ok(CompValue::Bool(*value)),
        CompExpr::Var(name) => env.get(name).cloned().ok_or(CompFail::Error),
        CompExpr::Int(value) => Ok(CompValue::Int(*value)),
        CompExpr::List(items) => items
            .iter()
            .map(|item| eval_expr(item, env))
            .collect::<Result<Vec<_>, _>>()
            .map(CompValue::List),
        CompExpr::Binary(op, left, right) => {
            eval_binary(*op, eval_expr(left, env)?, eval_expr(right, env)?)
        }
        CompExpr::Negate(inner) => match eval_expr(inner, env)? {
            CompValue::Int(value) => value
                .checked_neg()
                .map(CompValue::Int)
                .ok_or(CompFail::Error),
            _ => Err(CompFail::Error),
        },
        CompExpr::Index(target, index) => match (eval_expr(target, env)?, eval_expr(index, env)?) {
            (CompValue::List(items), CompValue::Int(at)) => usize::try_from(at)
                .ok()
                .and_then(|at| items.get(at).cloned())
                .ok_or(CompFail::Error),
            _ => Err(CompFail::Error),
        },
        CompExpr::Method(target, method) => {
            let value = eval_expr(target, env)?;
            match (method.as_str(), value) {
                ("to_string", CompValue::Int(n)) => Ok(CompValue::Str(n.to_string())),
                ("to_string", CompValue::Str(text)) => Ok(CompValue::Str(text)),
                ("to_string", CompValue::Bool(b)) => {
                    Ok(CompValue::Str(if b { "TRUE" } else { "FALSE" }.to_owned()))
                }
                ("size", CompValue::Str(text)) => i64::try_from(text.chars().count())
                    .map(CompValue::Int)
                    .map_err(|_| CompFail::Error),
                ("size", CompValue::List(items)) => i64::try_from(items.len())
                    .map(CompValue::Int)
                    .map_err(|_| CompFail::Error),
                ("is_empty", CompValue::List(items)) => Ok(CompValue::Bool(items.is_empty())),
                _ => Err(CompFail::Error),
            }
        }
        CompExpr::Equal(left, right) | CompExpr::NotEqual(left, right) => {
            let negate = matches!(expr, CompExpr::NotEqual(..));
            let equal = match (eval_expr(left, env)?, eval_expr(right, env)?) {
                (CompValue::Str(a), CompValue::Str(b)) => a == b,
                (CompValue::Bool(a), CompValue::Bool(b)) => a == b,
                (CompValue::Int(a), CompValue::Int(b)) => a == b,
                (CompValue::List(a), CompValue::List(b)) => a == b,
                _ => return Err(CompFail::Error),
            };
            Ok(CompValue::Bool(equal != negate))
        }
        CompExpr::And(left, right) | CompExpr::Or(left, right) => {
            let is_and = matches!(expr, CompExpr::And(..));
            let CompValue::Bool(a) = eval_expr(left, env)? else {
                return Err(CompFail::Error);
            };
            // Short-circuit: the right operand (which may reject the
            // match) only runs when the left does not decide.
            if a != is_and {
                return Ok(CompValue::Bool(a));
            }
            match eval_expr(right, env)? {
                CompValue::Bool(b) => Ok(CompValue::Bool(b)),
                _ => Err(CompFail::Error),
            }
        }
        CompExpr::Not(inner) => match eval_expr(inner, env)? {
            CompValue::Bool(value) => Ok(CompValue::Bool(!value)),
            _ => Err(CompFail::Error),
        },
        CompExpr::Call { name, args } => {
            // Arguments evaluate first, so a nested reject_match()
            // declines even inside an unknown call.
            for arg in args {
                eval_expr(arg, env)?;
            }
            if name == "reject_match" && args.is_empty() {
                // The standard's decline action: the definition does not
                // take this match.
                return Err(CompFail::Reject);
            }
            // Any other routine is unknown at parse time (15.3: module
            // definitions cannot be presupposed) — the evaluation fails
            // and the definition declines.
            Err(CompFail::Error)
        }
    }
}

/// Apply a binary operator: checked 64-bit integer arithmetic and
/// ordering, string `+` concatenation and string ordering. Mixed kinds
/// fail (no implicit conversion).
fn eval_binary(op: BinOp, left: CompValue, right: CompValue) -> Result<CompValue, CompFail> {
    match (left, right) {
        (CompValue::Int(a), CompValue::Int(b)) => {
            let arithmetic = match op {
                BinOp::Add => a.checked_add(b),
                BinOp::Sub => a.checked_sub(b),
                BinOp::Mul => a.checked_mul(b),
                BinOp::Div => a.checked_div(b),
                BinOp::Rem => a.checked_rem(b),
                BinOp::Lt => return Ok(CompValue::Bool(a < b)),
                BinOp::Le => return Ok(CompValue::Bool(a <= b)),
                BinOp::Gt => return Ok(CompValue::Bool(a > b)),
                BinOp::Ge => return Ok(CompValue::Bool(a >= b)),
            };
            arithmetic.map(CompValue::Int).ok_or(CompFail::Error)
        }
        (CompValue::Str(a), CompValue::Str(b)) => match op {
            BinOp::Add => Ok(CompValue::Str(a + &b)),
            BinOp::Lt => Ok(CompValue::Bool(a < b)),
            BinOp::Le => Ok(CompValue::Bool(a <= b)),
            BinOp::Gt => Ok(CompValue::Bool(a > b)),
            BinOp::Ge => Ok(CompValue::Bool(a >= b)),
            _ => Err(CompFail::Error),
        },
        _ => Err(CompFail::Error),
    }
}

/// Parse an integer literal token: decimal with `_` separators or `0x`
/// hexadecimal. Sized, based and real literals are outside the subset.
fn parse_int_literal(text: &str) -> Option<i64> {
    let digits: String = text.chars().filter(|c| *c != '_').collect();
    match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => digits
            .chars()
            .all(|c| c.is_ascii_digit())
            .then(|| digits.parse().ok())
            .flatten(),
    }
}

/// Recursive-descent parser for the restricted computed-body subset
/// over the recorded body tokens. Any construct outside the subset is a
/// parse failure (the body then declines).
struct CompParser<'a> {
    tokens: &'a [Token],
    parameters: &'a [(Option<String>, String, Vec<Token>)],
    cursor: usize,
}

impl<'a> CompParser<'a> {
    fn kind_at(&self, index: usize) -> Option<&'a TokenKind> {
        self.tokens.get(index).map(|token| &token.kind)
    }

    fn at_punct(&self, symbol: &str) -> bool {
        matches!(self.kind_at(self.cursor), Some(TokenKind::Punctuation(p)) if p == symbol)
    }

    /// Consume the punctuation `symbol` when present.
    fn take_punct(&mut self, symbol: &str) -> bool {
        if self.at_punct(symbol) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, symbol: &str) -> Result<(), ()> {
        if self.take_punct(symbol) {
            Ok(())
        } else {
            Err(())
        }
    }

    fn at_keyword(&self, word: &str) -> bool {
        matches!(self.kind_at(self.cursor), Some(TokenKind::Keyword(w)) if w == word)
    }

    /// The `;` terminating a simple statement. The body segment's
    /// trailing `;` is consumed by the definition scanner (15.4.6 — it
    /// terminates the body segment, not the expansion), so the last
    /// statement of the body may end without one.
    fn expect_statement_end(&mut self) -> Result<(), ()> {
        if self.take_punct(";") || self.cursor == self.tokens.len() {
            return Ok(());
        }
        Err(())
    }

    fn take_keyword(&mut self, word: &str) -> bool {
        if self.at_keyword(word) {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    /// Statements until end of tokens (`top`) or the closing `}`.
    fn parse_statement_list(&mut self, top: bool) -> Result<Vec<CompStmt>, ()> {
        let mut stmts = Vec::new();
        loop {
            match self.kind_at(self.cursor) {
                None => {
                    if top {
                        return Ok(stmts);
                    }
                    return Err(()); // unterminated block
                }
                Some(TokenKind::Punctuation(p)) if p == "}" => {
                    if top {
                        return Err(()); // stray closing brace
                    }
                    return Ok(stmts);
                }
                Some(_) => stmts.push(self.parse_statement()?),
            }
        }
    }

    fn parse_statement(&mut self) -> Result<CompStmt, ()> {
        if self.take_keyword("var") {
            let name = self.parse_name()?;
            if !self.take_punct(":=") {
                if self.take_punct(":") {
                    // `var name: <type> = expr;` — the type is recorded
                    // shape only; skip to the initializer.
                    while !self.take_punct("=") {
                        self.kind_at(self.cursor).ok_or(())?;
                        self.cursor += 1;
                    }
                } else {
                    self.expect_punct("=")?;
                }
            }
            let expr = self.parse_expr()?;
            self.expect_statement_end()?;
            return Ok(CompStmt::Assign { name, expr });
        }
        if self.take_keyword("return") {
            if self.take_punct(";") {
                return Ok(CompStmt::Return(None));
            }
            let expr = self.parse_expr()?;
            self.expect_statement_end()?;
            return Ok(CompStmt::Return(Some(expr)));
        }
        if self.take_keyword("if") {
            let cond = self.parse_expr()?;
            self.expect_punct("{")?;
            let then_body = self.parse_statement_list(false)?;
            self.expect_punct("}")?;
            let mut else_body = None;
            if self.take_keyword("else") {
                if self.at_keyword("if") {
                    // `else if` chain: the else branch is the nested if.
                    else_body = Some(vec![self.parse_statement()?]);
                } else {
                    self.expect_punct("{")?;
                    let body = self.parse_statement_list(false)?;
                    self.expect_punct("}")?;
                    else_body = Some(body);
                }
            }
            // The corpus style terminates an if with `};` — the
            // semicolon after the block is optional.
            self.take_punct(";");
            return Ok(CompStmt::If {
                cond,
                then_body,
                else_body,
            });
        }
        // A plain assignment `name = expr;` (the `==` comparison lexes
        // as one token, so a lone `=` is unambiguous).
        if let Some(TokenKind::Identifier(name)) = self.kind_at(self.cursor)
            && matches!(self.kind_at(self.cursor + 1), Some(TokenKind::Punctuation(p)) if p == "=")
        {
            let name = name.clone();
            self.cursor += 2;
            let expr = self.parse_expr()?;
            self.expect_statement_end()?;
            return Ok(CompStmt::Assign { name, expr });
        }
        let expr = self.parse_expr()?;
        self.expect_statement_end()?;
        Ok(CompStmt::Expr(expr))
    }

    /// A local-variable name: a plain identifier.
    fn parse_name(&mut self) -> Result<String, ()> {
        match self.kind_at(self.cursor) {
            Some(TokenKind::Identifier(word)) => {
                let name = word.clone();
                self.cursor += 1;
                Ok(name)
            }
            _ => Err(()),
        }
    }

    /// `expr := and (('or' | '||') and)*` — logical or binds loosest.
    fn parse_expr(&mut self) -> Result<CompExpr, ()> {
        let mut left = self.parse_and()?;
        while self.take_keyword("or") || self.take_punct("||") {
            let right = self.parse_and()?;
            left = CompExpr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    /// `and := not (('and' | '&&') not)*`.
    fn parse_and(&mut self) -> Result<CompExpr, ()> {
        let mut left = self.parse_not()?;
        while self.take_keyword("and") || self.take_punct("&&") {
            let right = self.parse_not()?;
            left = CompExpr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    /// `not := ('not' | '!') not | cmp`.
    fn parse_not(&mut self) -> Result<CompExpr, ()> {
        if self.take_keyword("not") || self.take_punct("!") {
            let inner = self.parse_not()?;
            return Ok(CompExpr::Not(Box::new(inner)));
        }
        self.parse_cmp()
    }

    /// `cmp := concat [('==' | '!=') concat]`.
    fn parse_cmp(&mut self) -> Result<CompExpr, ()> {
        let left = self.parse_relational()?;
        if self.take_punct("==") {
            let right = self.parse_relational()?;
            return Ok(CompExpr::Equal(Box::new(left), Box::new(right)));
        }
        if self.take_punct("!=") {
            let right = self.parse_relational()?;
            return Ok(CompExpr::NotEqual(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    /// `relational := additive [('<' | '<=' | '>' | '>=') additive]`.
    fn parse_relational(&mut self) -> Result<CompExpr, ()> {
        let left = self.parse_concat()?;
        for (symbol, op) in [
            ("<=", BinOp::Le),
            (">=", BinOp::Ge),
            ("<", BinOp::Lt),
            (">", BinOp::Gt),
        ] {
            if self.take_punct(symbol) {
                let right = self.parse_concat()?;
                return Ok(CompExpr::Binary(op, Box::new(left), Box::new(right)));
            }
        }
        Ok(left)
    }

    /// `additive := term (('+' | '-') term)*` — `+` also concatenates
    /// strings.
    fn parse_concat(&mut self) -> Result<CompExpr, ()> {
        let mut left = self.parse_term()?;
        loop {
            let op = if self.take_punct("+") {
                BinOp::Add
            } else if self.take_punct("-") {
                BinOp::Sub
            } else {
                return Ok(left);
            };
            let right = self.parse_term()?;
            left = CompExpr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    /// `term := unary (('*' | '/' | '%') unary)*`.
    fn parse_term(&mut self) -> Result<CompExpr, ()> {
        let mut left = self.parse_unary()?;
        loop {
            let op = if self.take_punct("*") {
                BinOp::Mul
            } else if self.take_punct("/") {
                BinOp::Div
            } else if self.take_punct("%") {
                BinOp::Rem
            } else {
                return Ok(left);
            };
            let right = self.parse_unary()?;
            left = CompExpr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    /// `unary := '-' unary | postfix`.
    fn parse_unary(&mut self) -> Result<CompExpr, ()> {
        if self.take_punct("-") {
            let inner = self.parse_unary()?;
            return Ok(CompExpr::Negate(Box::new(inner)));
        }
        self.parse_postfix()
    }

    /// `postfix := primary ('[' expr ']' | '.' name '(' ')')*`.
    fn parse_postfix(&mut self) -> Result<CompExpr, ()> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.take_punct("[") {
                let index = self.parse_expr()?;
                self.expect_punct("]")?;
                expr = CompExpr::Index(Box::new(expr), Box::new(index));
            } else if self.take_punct(".") {
                let name = match self.kind_at(self.cursor) {
                    Some(TokenKind::Identifier(word) | TokenKind::Keyword(word)) => word.clone(),
                    _ => return Err(()),
                };
                self.cursor += 1;
                self.expect_punct("(")?;
                self.expect_punct(")")?;
                expr = CompExpr::Method(Box::new(expr), name);
            } else {
                return Ok(expr);
            }
        }
    }

    fn parse_primary(&mut self) -> Result<CompExpr, ()> {
        match self.kind_at(self.cursor) {
            Some(TokenKind::StringLiteral(value)) => {
                // The token value keeps the escape sequences raw; the
                // string's value interprets them (matching how e string
                // values read everywhere else).
                let text = crate::interp::unescape(value);
                self.cursor += 1;
                Ok(CompExpr::Str(text))
            }
            Some(TokenKind::Number(text)) => {
                let value = parse_int_literal(text).ok_or(())?;
                self.cursor += 1;
                Ok(CompExpr::Int(value))
            }
            // `{ a; b }` list literal (separators `;` or `,`).
            Some(TokenKind::Punctuation(p)) if p == "{" => {
                self.cursor += 1;
                let mut items = Vec::new();
                while !self.take_punct("}") {
                    items.push(self.parse_expr()?);
                    if !self.take_punct(";") && !self.take_punct(",") && !self.at_punct("}") {
                        return Err(());
                    }
                }
                Ok(CompExpr::List(items))
            }
            Some(TokenKind::Keyword(word)) if word == "TRUE" => {
                self.cursor += 1;
                Ok(CompExpr::Bool(true))
            }
            Some(TokenKind::Keyword(word)) if word == "FALSE" => {
                self.cursor += 1;
                Ok(CompExpr::Bool(false))
            }
            // A `<...>` parameter reference: the matched submatch's text
            // as a string (the same resolution rules the simple body's
            // splicing uses). An unresolvable reference fails the body.
            Some(TokenKind::Punctuation(p)) if p == "<" => {
                self.cursor += 1;
                let mut inner = Vec::new();
                let mut closed = false;
                while self.cursor < self.tokens.len() {
                    if matches!(self.kind_at(self.cursor), Some(TokenKind::Punctuation(p)) if p == ">")
                    {
                        closed = true;
                        break;
                    }
                    inner.push(&self.tokens[self.cursor]);
                    self.cursor += 1;
                }
                if !closed {
                    return Err(());
                }
                self.cursor += 1; // '>'
                let submatch = resolve_reference(&inner, self.parameters).ok_or(())?;
                Ok(CompExpr::Str(render_tokens_text(&submatch)))
            }
            Some(TokenKind::Punctuation(p)) if p == "(" => {
                self.cursor += 1;
                let expr = self.parse_expr()?;
                self.expect_punct(")")?;
                Ok(expr)
            }
            Some(TokenKind::Identifier(name)) => {
                let name = name.clone();
                self.cursor += 1;
                if self.take_punct("(") {
                    let mut args = Vec::new();
                    if !self.take_punct(")") {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.take_punct(",") {
                                continue;
                            }
                            self.expect_punct(")")?;
                            break;
                        }
                    }
                    return Ok(CompExpr::Call { name, args });
                }
                Ok(CompExpr::Var(name))
            }
            _ => Err(()),
        }
    }
}
