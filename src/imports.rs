//! Shared import loader for the native CLI and the browser source bundle.
//!
//! The loader is pure: it reads imported files only through a caller-supplied
//! lookup closure. The CLI's closure reads files beside the importing file;
//! the browser bundle's closure consults only the in-memory bundle keys
//! (`sandbox::evaluate_bundle`). Both therefore agree on resolution order,
//! dependency identity, load order and diagnostics.
//!
//! Semantics:
//! - `import a;` members are collected in source order from every
//!   declaration, including members nested in `when` blocks.
//! - Each module name tries `a.e`, then `a/b.e` and `a-b.e` for a dotted
//!   name, relative to the importing file; the first hit wins.
//! - A file's identity is the string the lookup returns. Each identity is
//!   loaded once; a later import of an already loaded file is satisfied.
//! - Imported declarations precede the importing file's own (depth-first),
//!   and all files share one preprocessor state in that order.
//! - `E0205` reports a module with no matching file, `E0226` an import that
//!   would re-enter a file still being loaded (cyclic imports are not
//!   supported), and `E0227` an import chain deeper than
//!   [`MAX_IMPORT_DEPTH`] files.
//!
//! The cross-declaration well-formedness pass is not run here; callers run
//! it once over the merged declarations.

use crate::{
    ast::{Declaration, Member, Span},
    diagnostic::Diagnostic,
    lexer::Position,
    parser::{ParseState, parse_unchecked_with_state},
};
use std::collections::BTreeSet;

/// The longest supported chain of nested imports, entry file included.
pub const MAX_IMPORT_DEPTH: usize = 64;

/// A parse-stage diagnostic tagged with the identity of the file it
/// belongs to. Spans are positions within that file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiagnostic {
    pub file: String,
    pub diagnostic: Diagnostic,
}

/// The merged result of loading an entry file and its imports.
#[derive(Debug, Default)]
pub struct Loaded {
    /// Declarations in load order: imported files' before the importer's.
    pub declarations: Vec<Declaration>,
    /// Parse and resolution diagnostics in load order.
    pub diagnostics: Vec<FileDiagnostic>,
    /// File identities in load order; the entry file is last.
    pub files: Vec<String>,
    /// One record per loaded file, in the same order as `files`: where its
    /// declarations sit in `declarations` and which loaded files it
    /// imports. The name resolver models these as module scopes.
    pub modules: Vec<LoadedModule>,
    /// Imported file identities by [`crate::lexer::Position::file_tag`],
    /// starting at tag 1.
    tagged: Vec<String>,
}

impl Loaded {
    /// The imported file a position belongs to; `None` for the entry file
    /// (and for synthetic positions).
    pub fn file_of(&self, position: crate::lexer::Position) -> Option<&str> {
        let index = position.file_tag().checked_sub(1)?;
        self.tagged.get(index).map(String::as_str)
    }
}

/// One loaded file's slice of the merged declarations and its import edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedModule {
    pub file: String,
    /// Range of this file's declarations within [`Loaded::declarations`].
    pub declarations: std::ops::Range<usize>,
    /// Identities of the loaded files this file imports (unresolved,
    /// cyclic and too-deep imports are diagnostics and have no edge).
    pub imports: Vec<String>,
}

/// Candidate file names for one imported module name, relative to the
/// importing file's directory, in lookup order without duplicates.
pub fn candidates(name: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    for candidate in [
        format!("{name}.e"),
        format!("{}.e", name.replace('.', "/")),
        format!("{}.e", name.replace('.', "-")),
    ] {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

/// Load `source` (identified as `entry`) and the files it imports.
/// `lookup(importer, candidate)` resolves a candidate name relative to
/// the importing file's identity and returns the imported file's identity
/// and text, or `None` when there is no such file.
pub fn load<F>(entry: &str, source: &str, lookup: F) -> Loaded
where
    F: FnMut(&str, &str) -> Option<(String, String)>,
{
    let mut loader = Loader {
        lookup,
        state: ParseState::default(),
        stack: Vec::new(),
        done: BTreeSet::new(),
        loaded: Loaded::default(),
    };
    loader.load_file(entry.to_owned(), source);
    loader.loaded
}

struct Loader<F> {
    lookup: F,
    state: ParseState,
    stack: Vec<String>,
    done: BTreeSet<String>,
    loaded: Loaded,
}

impl<F> Loader<F>
where
    F: FnMut(&str, &str) -> Option<(String, String)>,
{
    fn load_file(&mut self, file: String, source: &str) {
        self.stack.push(file.clone());
        // Discover imports with a throwaway state first. The real parse
        // runs after imported files have contributed their definitions,
        // in include order, so the importing file sees them too.
        let discovery = parse_unchecked_with_state(source, &mut ParseState::default());
        let mut imports = Vec::new();
        let mut edges: Vec<String> = Vec::new();
        for declaration in &discovery.declarations {
            collect_imports(&declaration.members, &mut imports);
        }
        for (name, (start, end)) in imports {
            let found = candidates(&name)
                .iter()
                .find_map(|candidate| (self.lookup)(&file, candidate));
            let message = match found {
                None => Some((
                    "E0205",
                    format!("no file found for imported module '{name}'"),
                )),
                Some((dependency, _)) if self.stack.contains(&dependency) => Some((
                    "E0226",
                    format!(
                        "cyclic import of module '{name}' is not supported: {} -> {dependency}",
                        self.stack.join(" -> ")
                    ),
                )),
                Some((dependency, _)) if self.done.contains(&dependency) => {
                    if !edges.contains(&dependency) {
                        edges.push(dependency);
                    }
                    None
                }
                Some(_) if self.stack.len() >= MAX_IMPORT_DEPTH => Some((
                    "E0227",
                    format!(
                        "import of module '{name}' exceeds the {MAX_IMPORT_DEPTH}-file import depth limit"
                    ),
                )),
                Some((dependency, text)) => {
                    self.load_file(dependency.clone(), &text);
                    if !edges.contains(&dependency) {
                        edges.push(dependency);
                    }
                    None
                }
            };
            if let Some((code, message)) = message {
                self.loaded.diagnostics.push(FileDiagnostic {
                    file: file.clone(),
                    diagnostic: Diagnostic::new(code, message, start, end),
                });
            }
        }
        // The entry file (the bottom of the stack) stays untagged.
        self.state.file_base = if self.stack.len() == 1 {
            0
        } else {
            self.loaded.tagged.push(file.clone());
            self.loaded.tagged.len() << Position::FILE_SHIFT
        };
        let result = parse_unchecked_with_state(source, &mut self.state);
        let first = self.loaded.declarations.len();
        self.loaded.declarations.extend(result.declarations);
        self.loaded.modules.push(LoadedModule {
            file: file.clone(),
            declarations: first..self.loaded.declarations.len(),
            imports: edges,
        });
        self.loaded
            .diagnostics
            .extend(
                result
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| FileDiagnostic {
                        file: file.clone(),
                        diagnostic,
                    }),
            );
        self.stack.pop();
        self.done.insert(file.clone());
        self.loaded.files.push(file);
    }
}

fn collect_imports(members: &[Member], imports: &mut Vec<(String, Span)>) {
    for member in members {
        match member {
            Member::Import { names, span } => {
                imports.extend(names.iter().map(|name| (name.clone(), *span)));
            }
            Member::When(when) => collect_imports(&when.members, imports),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn load_map(entry: &str, files: &[(&str, &str)]) -> Loaded {
        let map: BTreeMap<_, _> = files.iter().copied().collect();
        load(entry, map[entry], |_, candidate| {
            map.get(candidate)
                .map(|text| (candidate.to_owned(), (*text).to_owned()))
        })
    }

    fn codes(loaded: &Loaded) -> Vec<&'static str> {
        loaded
            .diagnostics
            .iter()
            .map(|entry| entry.diagnostic.code)
            .collect()
    }

    #[test]
    fn dotted_names_try_three_candidates_once() {
        assert_eq!(candidates("a"), ["a.e"]);
        assert_eq!(candidates("a.b"), ["a.b.e", "a/b.e", "a-b.e"]);
    }

    #[test]
    fn shared_imports_load_once_in_dependency_order() {
        let loaded = load_map(
            "main.e",
            &[
                ("main.e", "import a, b;\nstruct m {};"),
                ("a.e", "import c;\nstruct a {};"),
                ("b.e", "import c;\nstruct b {};"),
                ("c.e", "struct c {};"),
            ],
        );
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert_eq!(loaded.files, ["c.e", "a.e", "b.e", "main.e"]);
        let edges: Vec<_> = loaded
            .modules
            .iter()
            .map(|m| (m.file.as_str(), m.declarations.clone(), m.imports.clone()))
            .collect();
        assert_eq!(
            edges,
            [
                ("c.e", 0..1, vec![]),
                ("a.e", 1..3, vec!["c.e".to_owned()]),
                ("b.e", 3..5, vec!["c.e".to_owned()]),
                ("main.e", 5..7, vec!["a.e".to_owned(), "b.e".to_owned()]),
            ]
        );
    }

    #[test]
    fn when_nested_imports_resolve() {
        let loaded = load_map(
            "main.e",
            &[
                ("main.e", "struct m { k: [A, B]; when A m { import n; }; };"),
                ("n.e", "struct n {};"),
            ],
        );
        assert!(loaded.diagnostics.is_empty(), "{:?}", loaded.diagnostics);
        assert_eq!(loaded.files, ["n.e", "main.e"]);
    }

    #[test]
    fn cycles_and_missing_modules_report_diagnostics() {
        let loaded = load_map(
            "a.e",
            &[
                ("a.e", "import b;\nstruct a {};"),
                ("b.e", "import a, gone;\nstruct b {};"),
            ],
        );
        assert_eq!(codes(&loaded), ["E0226", "E0205"]);
        assert_eq!(
            loaded.diagnostics[0].diagnostic.message,
            "cyclic import of module 'a' is not supported: a.e -> b.e -> a.e"
        );
        assert_eq!(loaded.diagnostics[0].file, "b.e");
        assert_eq!(loaded.diagnostics[0].diagnostic.start.column, 1);
        assert_eq!(loaded.files, ["b.e", "a.e"]);
    }

    #[test]
    fn import_chains_are_depth_limited() {
        let sources: Vec<(String, String)> = (0..=MAX_IMPORT_DEPTH)
            .map(|index| (format!("m{index}.e"), format!("import m{};", index + 1)))
            .collect();
        let files: Vec<(&str, &str)> = sources
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let loaded = load_map("m0.e", &files);
        assert_eq!(codes(&loaded), ["E0227"]);
        assert_eq!(loaded.files.len(), MAX_IMPORT_DEPTH);
    }
}
