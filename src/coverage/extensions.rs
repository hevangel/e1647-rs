//! Item `using also` extension overrides (14.6).
//!
//! An `is also` extension of a cover group can change the options of an
//! item declared earlier in the merged base-then-extension order:
//!
//! - `item name using also <options>;` names an earlier basic item, or an
//!   earlier cross/transition by its effective name;
//! - `cross a, b using also <options>;` and `transition a using also
//!   <options>;` name the earlier derived item with the same kind and
//!   sources.
//!
//! The extension entries are appended to the target's recorded option
//! tokens, so the last entry of an option wins and options the extension
//! does not mention keep their earlier values. Inside the Boolean filter
//! options (`ignore`, `illegal`, `when` and their instance variants), the
//! `prev` keyword stands for the option's earlier expression, so an
//! extension can narrow or widen a filter instead of replacing it.
//!
//! Folding runs on the composed type view before constant resolution, so
//! every later stage (structural validation, the type pass, schema
//! construction and sampling) sees one item with its effective options.
//! Placement errors report E0224 and drop the extension entry:
//! `using also` outside an `is also` extension, a restated type or sampled
//! expression, an unknown or ambiguous target, an empty option list, a
//! `name` change, and `prev` outside a filter option or without an earlier
//! value.

use super::{derived_name, option_entries, option_value, token_word};
use crate::ast::{CoverItemDecl, CoverItemKind};
use crate::diagnostic::Diagnostic;
use crate::elab::ElaboratedType;
use crate::lexer::{Token, TokenKind};
use std::collections::{BTreeMap, BTreeSet};

/// Options whose value is a Boolean expression that `prev` may compose.
const PREV_OPTIONS: [&str; 6] = [
    "ignore",
    "illegal",
    "when",
    "instance_ignore",
    "instance_illegal",
    "instance_no_collect",
];

fn is_using_also(item: &CoverItemDecl) -> bool {
    item.using.first().and_then(token_word) == Some("also")
}

fn error(message: impl Into<String>, at: &Token) -> Diagnostic {
    Diagnostic::new("E0224", message, at.start, at.end)
}

fn item_error(message: impl Into<String>, item: &CoverItemDecl) -> Diagnostic {
    Diagnostic::new("E0224", message, item.span.0, item.span.1)
}

fn punct(symbol: &str, at: &Token) -> Token {
    Token {
        kind: TokenKind::Punctuation(symbol.to_owned()),
        start: at.start,
        end: at.end,
    }
}

fn is_prev(token: &Token) -> bool {
    matches!(&token.kind, TokenKind::Keyword(word) if word == "prev")
}

fn display_name(item: &CoverItemDecl) -> String {
    match item.kind {
        CoverItemKind::Item => item
            .names
            .first()
            .map_or(String::new(), |(name, _)| name.clone()),
        _ => derived_name(item),
    }
}

/// The options of `using also (a = .., b = ..)` without the parentheses
/// that group the whole list.
fn ungrouped(tokens: &[Token]) -> &[Token] {
    let symbol = |token: &Token, expected: &str| matches!(&token.kind, TokenKind::Punctuation(p) if p == expected);
    let [first, inner @ .., last] = tokens else {
        return tokens;
    };
    if !symbol(first, "(") || !symbol(last, ")") {
        return tokens;
    }
    // The first `(` must be the one the last `)` closes.
    let mut depth = 0usize;
    for token in inner {
        if symbol(token, "(") {
            depth += 1;
        } else if symbol(token, ")") {
            let Some(outer) = depth.checked_sub(1) else {
                return tokens;
            };
            depth = outer;
        }
    }
    inner
}

/// Fold every `using also` entry into its target item; returns the
/// placement diagnostics.
pub(crate) fn fold_using_also(types: &mut [ElaboratedType]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for ty in types {
        fold_type(ty, &mut diagnostics);
    }
    diagnostics
}

fn fold_type(ty: &mut ElaboratedType, diagnostics: &mut Vec<Diagnostic>) {
    if !ty
        .covers
        .iter()
        .flat_map(|decl| &decl.items)
        .any(is_using_also)
    {
        return;
    }
    let mut seen = BTreeSet::new();
    let names: Vec<String> = ty
        .covers
        .iter()
        .filter(|decl| seen.insert(decl.name.clone()))
        .map(|decl| decl.name.clone())
        .collect();
    // Effective option tokens per target (decl, item) and the extension
    // entries removed after folding.
    let mut effective: BTreeMap<(usize, usize), Vec<Token>> = BTreeMap::new();
    let mut removed: BTreeSet<(usize, usize)> = BTreeSet::new();
    for group in &names {
        // The merged order used by source-graph validation: base
        // declarations first, then extensions in source order.
        let order: Vec<usize> = (0..ty.covers.len())
            .filter(|&index| ty.covers[index].name == *group && !ty.covers[index].is_also)
            .chain(
                (0..ty.covers.len())
                    .filter(|&index| ty.covers[index].name == *group && ty.covers[index].is_also),
            )
            .collect();
        let mut known: Vec<(usize, usize)> = Vec::new();
        for &decl_index in &order {
            let decl = &ty.covers[decl_index];
            for (item_index, item) in decl.items.iter().enumerate() {
                if !is_using_also(item) {
                    known.push((decl_index, item_index));
                    continue;
                }
                removed.insert((decl_index, item_index));
                match fold_entry(ty, decl_index, item, &known, &effective) {
                    Ok((target, tokens)) => {
                        effective.insert(target, tokens);
                    }
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
        }
    }
    for ((decl_index, item_index), tokens) in effective {
        ty.covers[decl_index].items[item_index].using = tokens;
    }
    for (decl_index, decl) in ty.covers.iter_mut().enumerate() {
        let mut index = 0;
        decl.items.retain(|_| {
            let keep = !removed.contains(&(decl_index, index));
            index += 1;
            keep
        });
    }
}

type Target = (usize, usize);

fn fold_entry(
    ty: &ElaboratedType,
    decl_index: usize,
    item: &CoverItemDecl,
    known: &[Target],
    effective: &BTreeMap<Target, Vec<Token>>,
) -> Result<(Target, Vec<Token>), Diagnostic> {
    let decl = &ty.covers[decl_index];
    let also = &item.using[0];
    if !decl.is_also {
        return Err(error(
            "item 'using also' is only valid in a 'cover ... is also' extension (14.6)",
            also,
        ));
    }
    if item.ty.is_some() || item.expr.is_some() {
        return Err(item_error(
            "'using also' extends an existing coverage item and cannot restate its type or sampled expression (14.6)",
            item,
        ));
    }
    let entries: Vec<&[Token]> = option_entries(ungrouped(&item.using[1..])).collect();
    if entries.is_empty() {
        return Err(error(
            "'using also' requires at least one option (14.6)",
            also,
        ));
    }
    let item_at = |&(d, i): &Target| &ty.covers[d].items[i];
    let candidates: Vec<Target> = known
        .iter()
        .copied()
        .filter(|target| {
            let candidate = item_at(target);
            match item.kind {
                CoverItemKind::Item => {
                    let name = item.names.first().map(|(name, _)| name.as_str());
                    Some(display_name(candidate).as_str()) == name
                }
                kind => {
                    candidate.kind == kind
                        && candidate.names.len() == item.names.len()
                        && candidate
                            .names
                            .iter()
                            .zip(&item.names)
                            .all(|((left, _), (right, _))| left == right)
                }
            }
        })
        .collect();
    let target = match candidates.as_slice() {
        [target] => *target,
        [] => {
            return Err(item_error(
                format!(
                    "'using also' names no earlier coverage item '{}' in group '{}' (14.6)",
                    display_name(item),
                    decl.name
                ),
                item,
            ));
        }
        _ => {
            return Err(item_error(
                format!(
                    "'using also' target '{}' is ambiguous in group '{}'; extend it by name with 'item <name> using also' (14.6)",
                    display_name(item),
                    decl.name
                ),
                item,
            ));
        }
    };
    let mut tokens = effective
        .get(&target)
        .cloned()
        .unwrap_or_else(|| item_at(&target).using.clone());
    let previous = tokens.clone();
    for entry in entries {
        let name = token_word(&entry[0]).unwrap_or_default();
        if name == "name" && item_at(&target).kind != CoverItemKind::Item {
            return Err(error(
                "'using also' cannot rename a derived coverage item (14.4-14.6)",
                &entry[0],
            ));
        }
        let mut folded = Vec::with_capacity(entry.len());
        for token in entry {
            if !is_prev(token) {
                folded.push(token.clone());
                continue;
            }
            if !PREV_OPTIONS.contains(&name) {
                return Err(error(
                    "'prev' is only valid in a 'using also' ignore/illegal/when filter option (14.6)",
                    token,
                ));
            }
            let Some(earlier) = option_value(&previous, name) else {
                return Err(error(
                    format!(
                        "'prev' in 'using also' {name} requires an earlier {name} value (14.6)"
                    ),
                    token,
                ));
            };
            folded.push(punct("(", token));
            folded.extend(earlier.iter().cloned());
            folded.push(punct(")", token));
        }
        if !tokens.is_empty() {
            tokens.push(punct(",", &entry[0]));
        }
        tokens.extend(folded);
    }
    Ok((target, tokens))
}
