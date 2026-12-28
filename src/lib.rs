//! Experimental language tooling for the IEEE 1647 `e` verification language.
//!
//! **Not** a complete compiler or simulator. Implemented so far: a tokenizer
//! for a growing lexical subset ([`lexer`]) and a parser with a typed AST,
//! minimal well-formedness checks and spanned diagnostics
//! ([`parser`], [`ast`], [`check`]), member composition that folds
//! `like` chains and `extend` blocks into per-type member lists
//! ([`elab`]), and an interpreter that executes the non-temporal statement
//! subset, including `gen` as a seeded rejection sampler with reduced-set
//! generation for range-generated (`~`) fields ([`interp`]).
//! The clause 12 temporal-engine core evaluates sampled normal forms
//! over explicit finite paths ([`temporal`]), and the run loop drives
//! it: an event log fed by `emit`, a clause 13.2.2 scheduler running
//! started TCMs concurrently (round-robin turns suspending at
//! `wait`/`sync`), and quit-time `expect`/`assume` monitoring. The
//! clause 21 preprocessor applies `#define` replacement rules as a
//! token pre-pass ([`preproc`]), and the clause 26 `table … with { … }`
//! construct expands as the pre-pass between it and the macro engine
//! ([`tables`]). The conservative per-expression type check over the
//! composed types reports definite mismatches only ([`typing`]).
//! See docs/ROADMAP.md for what is
//! deliberately not implemented yet.

pub mod ast;
pub mod builtins;
pub mod check;
pub mod coverage;
mod crc;
pub mod diagnostic;
pub mod elab;
pub mod hdl;
pub mod imports;
pub mod interp;
pub mod lexer;
pub mod macros;
pub mod messages;
mod methods;
pub mod numeral;
pub mod parser;
pub mod preproc;
pub mod resolve;
pub mod sandbox;
pub mod solve;
mod string_match;
pub mod tables;
pub mod temporal;
pub mod timeline;
pub mod typing;
mod xlsx;
