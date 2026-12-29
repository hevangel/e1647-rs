//! Browser pipeline. This is an experimental API, not an IEEE conformance
//! claim. [`evaluate`] accepts one source and rejects imports rather than
//! silently ignoring them. [`evaluate_bundle`] accepts an in-memory source
//! bundle and resolves imports only against its keys through the shared
//! loader ([`crate::imports`]); it never touches a filesystem. The shipped
//! client runs the WASM ABI in a disposable worker with a deadline and a
//! build-time memory maximum; native library calls do not acquire those
//! isolation limits.

use crate::{ast::Member, coverage::TypeCoverage, diagnostic::Diagnostic};
use std::collections::BTreeMap;

pub const API_VERSION: u32 = 1;
/// Additive ABI revision within API version 1: revision 2 adds bundles.
pub const ABI_REVISION: u32 = 2;
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
pub const MAX_RESULT_BYTES: usize = 1024 * 1024;
/// The most files one source bundle may contain.
pub const MAX_BUNDLE_FILES: usize = 64;
/// The longest bundle path, in UTF-8 bytes.
pub const MAX_BUNDLE_PATH_BYTES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Parse,
    Check,
    Run,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Check => "check",
            Self::Run => "run",
        }
    }
}

#[derive(Debug)]
pub struct Response {
    pub operation: Operation,
    pub seed: u64,
    pub diagnostics: Vec<Diagnostic>,
    pub output: String,
    pub coverage: Vec<TypeCoverage>,
    pub dut_errors: usize,
    pub error: Option<(&'static str, &'static str)>,
    /// Present for bundle requests that passed bundle validation.
    pub bundle: Option<BundleInfo>,
}

/// Dependency identity for a bundle request: the entry path, the bundle
/// paths actually loaded (load order, entry last) and, for each parse-stage
/// diagnostic by index, the bundle path it belongs to. Later-stage
/// diagnostics (well-formedness over the merged files, elaboration,
/// typing, run) have no file attribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BundleInfo {
    pub entry: String,
    pub files: Vec<String>,
    pub diagnostic_files: Vec<String>,
}

impl Response {
    fn new(operation: Operation, seed: u64) -> Self {
        Self {
            operation,
            seed,
            diagnostics: Vec::new(),
            output: String::new(),
            coverage: Vec::new(),
            dut_errors: 0,
            error: None,
            bundle: None,
        }
    }

    pub fn ok(&self) -> bool {
        self.error.is_none() && self.diagnostics.is_empty() && self.dut_errors == 0
    }

    /// JSON v1 uses decimal strings for the seed, counters and bucket bounds so
    /// JavaScript never rounds a 64/128-bit integer through Number.
    pub fn to_json(&self) -> String {
        if self.output.len() > MAX_RESULT_BYTES {
            return api_error_json(
                "result_limit",
                "The result exceeds the browser response limit",
            );
        }
        // Bundle responses add a `file` member to each diagnostic: the
        // bundle path its position is in.
        let file = |index: usize| match &self.bundle {
            None => String::new(),
            Some(bundle) => format!(
                ",\"file\":{}",
                bundle
                    .diagnostic_files
                    .get(index)
                    .map_or("null".to_owned(), |file| json_string(file))
            ),
        };
        let diagnostics = self.diagnostics.iter().enumerate().map(|(index, diagnostic)| format!(
            "{{\"code\":{},\"message\":{},\"start\":{{\"byte\":{},\"line\":{},\"column\":{}}},\"end\":{{\"byte\":{},\"line\":{},\"column\":{}}}{}}}",
            json_string(diagnostic.code), json_string(&diagnostic.message),
            diagnostic.start.offset(), diagnostic.start.line, diagnostic.start.column,
            diagnostic.end.offset(), diagnostic.end.line, diagnostic.end.column, file(index),
        )).collect::<Vec<_>>().join(",");
        let coverage = self.coverage.iter().flat_map(|ty| ty.groups.iter().map(|group| {
            let items = group.items.iter().map(|item| {
                let buckets = item.buckets.iter().map(|bucket| {
                    let (lo, hi) = bucket.bounds_text();
                    let intervals = bucket.interval_texts();
                    let upper_inclusive = if bucket.real_bounds().is_some() {
                        format!(",\"upperInclusive\":{}", bucket.upper_inclusive())
                    } else {
                        String::new()
                    };
                    let upper_bound = if intervals.len() > 1 {
                        // lo/hi are the envelope; the bucket covers only these parts.
                        let parts = intervals.iter().map(|(lo, hi)| format!(
                            "{{\"lo\":{},\"hi\":{}}}",
                            json_string(lo), json_string(hi),
                        )).collect::<Vec<_>>().join(",");
                        format!("{upper_inclusive},\"intervals\":[{parts}]")
                    } else {
                        upper_inclusive
                    };
                    format!(
                        "{{\"lo\":{},\"hi\":{},\"label\":{},\"hits\":{},\"goal\":{},\"excluded\":{}{upper_bound}}}",
                        json_string(&lo), json_string(&hi), json_string(&bucket.label),
                        json_string(&bucket.hits.to_string()), json_string(&bucket.goal.to_string()), bucket.excluded,
                    )
                }).collect::<Vec<_>>().join(",");
                format!("{{\"name\":{},\"samples\":{},\"ungradeableHits\":{},\"buckets\":[{}]}}",
                    json_string(&item.name), json_string(&item.samples.to_string()), json_string(&item.ungradeable_hits.to_string()), buckets)
            }).collect::<Vec<_>>().join(",");
            let derived = group.derived.iter().enumerate().map(|(derived_index, item)| {
                let kind = match item.kind {
                    crate::ast::CoverItemKind::Cross => "cross",
                    crate::ast::CoverItemKind::Transition => "transition",
                    crate::ast::CoverItemKind::Item => unreachable!("derived coverage kind"),
                };
                let sources = item.sources.iter().map(|source| json_string(source)).collect::<Vec<_>>().join(",");
                // Keep an array: distinct bucket identities can have the same
                // rendered label, and a label-keyed object would lose data.
                let combinations = item.combos.iter().map(|(label, hits)| format!(
                    "{{\"label\":{},\"hits\":{}}}", json_string(label), json_string(&hits.to_string()),
                )).collect::<Vec<_>>().join(",");
                let bucket_ids = item
                    .bucket_identities()
                    .iter()
                    .map(|ids| {
                        format!(
                            "[{}]",
                            ids.iter()
                                .map(|id| json_string(id))
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let unsampled = group
                    .derived_unsampled_bucket_identities(derived_index)
                    .map_or_else(
                    || "null".to_owned(),
                    |combinations| {
                        format!(
                            "[{}]",
                            combinations
                                .iter()
                                .map(|ids| {
                                    format!(
                                        "[{}]",
                                        ids.iter()
                                            .map(|id| json_string(id))
                                            .collect::<Vec<_>>()
                                            .join(",")
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    },
                );
                let total = item.total_combos.map_or("null".to_owned(), |total| json_string(&total.to_string()));
                format!("{{\"name\":{},\"kind\":{},\"sources\":[{}],\"samples\":{},\"goal\":{},\"weight\":{},\"totalCombos\":{},\"grade\":{},\"combinations\":[{}],\"bucketIds\":[{}],\"unsampled\":{}}}",
                    json_string(&item.name), json_string(kind), sources, json_string(&item.samples.to_string()),
                    json_string(&item.goal.to_string()), json_string(&item.weight.to_string()), total, json_grade(item.grade()), combinations, bucket_ids, unsampled)
            }).collect::<Vec<_>>().join(",");
            format!("{{\"type\":{},\"name\":{},\"unit\":{},\"samples\":{},\"grade\":{},\"items\":[{}],\"derived\":[{}]}}",
                json_string(&ty.type_name), json_string(&group.name),
                group.unit_instance.as_deref().map_or("null".to_owned(), json_string), json_string(&group.samples.to_string()), json_grade(group.grade()), items, derived)
        })).collect::<Vec<_>>().join(",");
        let error = self.error.map_or("null".to_owned(), |(code, message)| {
            format!(
                "{{\"code\":{},\"message\":{}}}",
                json_string(code),
                json_string(message)
            )
        });
        // Bundle responses also name the entry and the loaded files.
        let bundle = self.bundle.as_ref().map_or(String::new(), |bundle| {
            format!(
                ",\"entry\":{},\"files\":[{}]",
                json_string(&bundle.entry),
                bundle
                    .files
                    .iter()
                    .map(|file| json_string(file))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        });
        if diagnostics
            .len()
            .saturating_add(coverage.len())
            .saturating_add(self.output.len())
            .saturating_add(bundle.len())
            > MAX_RESULT_BYTES
        {
            return api_error_json(
                "result_limit",
                "The result exceeds the browser response limit",
            );
        }
        let json = format!(
            "{{\"version\":{API_VERSION},\"operation\":{},\"seed\":{},\"ok\":{},\"output\":{},\"diagnostics\":[{}],\"dutErrors\":{},\"coverage\":[{}],\"error\":{}{}}}",
            json_string(self.operation.name()),
            json_string(&self.seed.to_string()),
            self.ok(),
            json_string(&self.output),
            diagnostics,
            self.dut_errors,
            coverage,
            error,
            bundle
        );
        if json.len() > MAX_RESULT_BYTES {
            api_error_json(
                "result_limit",
                "The result exceeds the browser response limit",
            )
        } else {
            json
        }
    }
}

fn json_grade(grade: Option<f64>) -> String {
    grade
        .filter(|value| value.is_finite())
        .map_or("null".to_owned(), |value| value.to_string())
}

fn json_string(value: &str) -> String {
    use std::fmt::Write;
    let mut json = String::from("\"");
    for character in value.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            character if character <= '\u{1f}' => {
                write!(json, "\\u{:04x}", character as u32).expect("String writes cannot fail");
            }
            character => json.push(character),
        }
    }
    json.push('"');
    json
}

fn api_error_json(code: &str, message: &str) -> String {
    format!(
        "{{\"version\":{API_VERSION},\"ok\":false,\"output\":\"\",\"diagnostics\":[],\"coverage\":[],\"dutErrors\":0,\"error\":{{\"code\":{},\"message\":{}}}}}",
        json_string(code),
        json_string(message)
    )
}

fn contains_import(members: &[Member]) -> bool {
    members.iter().any(|member| match member {
        Member::Import { .. } => true,
        Member::When(when) => contains_import(&when.members),
        _ => false,
    })
}

/// Parse/check/run one UTF-8 source with the same staged front-end and
/// interpreter as the native library. No multi-file loader is invoked:
/// imports, including imports nested in `when` members, are rejected.
pub fn evaluate(source: &str, operation: Operation, seed: u64) -> Response {
    let mut response = Response::new(operation, seed);
    if source.len() > MAX_SOURCE_BYTES {
        response.error = Some(("input_limit", "The source exceeds the browser input limit"));
        return response;
    }
    let parsed = crate::parser::parse_unchecked(source);
    response.diagnostics = parsed.diagnostics;
    if !response.diagnostics.is_empty() {
        return response;
    }
    if parsed
        .declarations
        .iter()
        .any(|declaration| contains_import(&declaration.members))
    {
        response.error = Some((
            "unsupported_import",
            "The single-source API does not resolve imports; submit a source bundle",
        ));
        return response;
    }
    let names = crate::resolve::ResolveModel::from_declarations(&parsed.declarations);
    finish(response, &parsed.declarations, names)
}

/// Whether `path` is a normalized relative bundle path: 1 to
/// [`MAX_BUNDLE_PATH_BYTES`] bytes of `/`-separated components, none
/// empty, `.` or `..`, without backslashes, colons or control characters.
/// Such a path cannot name anything outside the bundle.
pub fn is_bundle_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_BUNDLE_PATH_BYTES
        && !path
            .chars()
            .any(|character| character == '\\' || character == ':' || character.is_control())
        && path
            .split('/')
            .all(|component| !matches!(component, "" | "." | ".."))
}

fn validate_bundle(entry: &str, files: &[(&str, &str)]) -> Result<(), ApiError> {
    if files.len() > MAX_BUNDLE_FILES {
        return Err(("bundle_limit", "The bundle contains more than 64 files"));
    }
    let total = files.iter().fold(0usize, |total, (path, source)| {
        total
            .saturating_add(path.len())
            .saturating_add(source.len())
    });
    if total > MAX_SOURCE_BYTES {
        return Err(("input_limit", "The bundle exceeds the browser input limit"));
    }
    if !files.iter().all(|(path, _)| is_bundle_path(path)) {
        return Err((
            "invalid_path",
            "Bundle paths must be normalized relative paths",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    if !files.iter().all(|(path, _)| seen.insert(*path)) {
        return Err(("duplicate_path", "A bundle path occurs more than once"));
    }
    if !seen.contains(entry) {
        return Err(("missing_entry", "The entry path is not in the bundle"));
    }
    Ok(())
}

/// Parse/check/run an in-memory source bundle starting at `entry`. Paths
/// must satisfy [`is_bundle_path`]; aggregate path and source bytes are
/// limited to [`MAX_SOURCE_BYTES`] and the file count to
/// [`MAX_BUNDLE_FILES`]. `import a;` in `dir/x.e` resolves to the bundle
/// key `dir/a.e` with the native CLI's rules ([`crate::imports`]); only
/// bundle keys are consulted, so resolution cannot escape the bundle.
/// The result depends only on the bundle content, entry, operation and
/// seed, not on the order of `files`.
pub fn evaluate_bundle(
    entry: &str,
    files: &[(&str, &str)],
    operation: Operation,
    seed: u64,
) -> Response {
    let mut response = Response::new(operation, seed);
    if let Err(error) = validate_bundle(entry, files) {
        response.error = Some(error);
        return response;
    }
    let bundle: BTreeMap<&str, &str> = files.iter().copied().collect();
    let loaded = crate::imports::load(entry, bundle[entry], |importer, candidate| {
        let key = match importer.rsplit_once('/') {
            Some((directory, _)) => format!("{directory}/{candidate}"),
            None => candidate.to_owned(),
        };
        if !is_bundle_path(&key) {
            return None;
        }
        let source = bundle.get(key.as_str())?;
        Some((key, (*source).to_owned()))
    });
    let (diagnostic_files, diagnostics) = loaded
        .diagnostics
        .iter()
        .map(|entry| (entry.file.clone(), entry.diagnostic.clone()))
        .unzip();
    response.diagnostics = diagnostics;
    response.bundle = Some(BundleInfo {
        entry: entry.to_owned(),
        files: loaded.files.clone(),
        diagnostic_files,
    });
    if !response.diagnostics.is_empty() {
        return response;
    }
    let names = crate::resolve::ResolveModel::from_loaded(&loaded);
    let mut response = finish(response, &loaded.declarations, names);
    if let Some(bundle) = &mut response.bundle {
        bundle.diagnostic_files = response
            .diagnostics
            .iter()
            .map(|diagnostic| loaded.file_of(diagnostic.start).unwrap_or(entry).to_owned())
            .collect();
    }
    response
}

/// An API error: stable code and message.
pub type ApiError = (&'static str, &'static str);
/// A decoded bundle: the entry path and the `(path, source)` files.
pub type DecodedBundle<'a> = (&'a str, Vec<(&'a str, &'a str)>);
const MALFORMED_BUNDLE: ApiError = ("invalid_bundle", "The bundle encoding is malformed");

/// Split `length` bytes off the front of `cursor`, or fail as malformed.
fn take<'a>(cursor: &mut &'a [u8], length: usize) -> Result<&'a [u8], ApiError> {
    if cursor.len() < length {
        return Err(MALFORMED_BUNDLE);
    }
    let (head, tail) = cursor.split_at(length);
    *cursor = tail;
    Ok(head)
}

fn take_u32(cursor: &mut &[u8]) -> Result<usize, ApiError> {
    let bytes = take(cursor, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

fn take_text<'a>(cursor: &mut &'a [u8], length: usize) -> Result<&'a str, ApiError> {
    std::str::from_utf8(take(cursor, length)?)
        .map_err(|_| ("invalid_utf8", "The bundle is not valid UTF-8"))
}

/// Decode the ABI bundle encoding: little-endian u32 file count, u32 entry
/// index, then per file a u32 path length, u32 source length, the path
/// bytes and the source bytes. The encoding must consume `bytes` exactly.
/// Returns the entry path and the files.
pub fn decode_bundle(bytes: &[u8]) -> Result<DecodedBundle<'_>, ApiError> {
    let mut cursor = bytes;
    let count = take_u32(&mut cursor)?;
    let entry = take_u32(&mut cursor)?;
    if count > MAX_BUNDLE_FILES {
        return Err(("bundle_limit", "The bundle contains more than 64 files"));
    }
    if entry >= count {
        return Err(MALFORMED_BUNDLE);
    }
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        let path_length = take_u32(&mut cursor)?;
        let source_length = take_u32(&mut cursor)?;
        let path = take_text(&mut cursor, path_length)?;
        let source = take_text(&mut cursor, source_length)?;
        files.push((path, source));
    }
    if !cursor.is_empty() {
        return Err(MALFORMED_BUNDLE);
    }
    Ok((files[entry].0, files))
}

/// Evaluate an ABI-encoded bundle and serialize the response.
pub fn evaluate_encoded_bundle(bytes: &[u8], operation: Operation, seed: u64) -> String {
    match decode_bundle(bytes) {
        Ok((entry, files)) => evaluate_bundle(entry, &files, operation, seed).to_json(),
        Err((code, message)) => api_error_json(code, message),
    }
}

/// The stages after parsing, shared by single-source and bundle requests:
/// well-formedness over the merged declarations, then (for check/run)
/// composition and typing, then (for run) interpretation.
fn finish(
    mut response: Response,
    declarations: &[crate::ast::Declaration],
    names: crate::resolve::ResolveModel,
) -> Response {
    let operation = response.operation;
    // `names` is the one binding model for checking, elaboration and the
    // run (TS-01).
    response
        .diagnostics
        .extend(crate::check::check_declarations_with(declarations, &names));
    if !response.diagnostics.is_empty() || operation == Operation::Parse {
        return response;
    }
    let elaborated = crate::elab::elaborate_with(declarations, names);
    response
        .diagnostics
        .extend(elaborated.diagnostics.iter().cloned());
    let mut type_diagnostics = crate::typing::check_types(&elaborated);
    crate::diagnostic::drop_explained(&mut type_diagnostics, &response.diagnostics);
    response.diagnostics.extend(type_diagnostics);
    if !response.diagnostics.is_empty() || operation == Operation::Check {
        return response;
    }
    let result = crate::interp::run(&elaborated, response.seed);
    response.output = result.output;
    response.diagnostics = result.diagnostics;
    response.coverage = result.coverage;
    response.dut_errors = result.dut_errors;
    response
}

#[cfg(target_arch = "wasm32")]
mod abi {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    const MAX_HANDLES: usize = 8;
    struct Input {
        bytes: Box<[u8]>,
        length: u32,
    }
    #[derive(Default)]
    struct Buffers {
        inputs: BTreeMap<u32, Input>,
        results: BTreeMap<u32, Box<[u8]>>,
        next: u32,
    }
    thread_local! { static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default()); }

    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_api_version() -> u32 {
        API_VERSION
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_source_limit() -> u32 {
        MAX_SOURCE_BYTES as u32
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_abi_revision() -> u32 {
        ABI_REVISION
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_bundle_file_limit() -> u32 {
        MAX_BUNDLE_FILES as u32
    }

    /// Only pointers to owned registered buffers are accepted by execute.
    /// The ABI never dereferences a pointer supplied by its caller.
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_alloc(length: u32) -> u32 {
        BUFFERS.with_borrow_mut(|buffers| {
            if length as usize > MAX_SOURCE_BYTES || buffers.inputs.len() >= MAX_HANDLES {
                return 0;
            }
            let mut bytes = vec![0; (length as usize).max(1)].into_boxed_slice();
            let pointer = bytes.as_mut_ptr() as u32;
            buffers.inputs.insert(pointer, Input { bytes, length });
            pointer
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_free(pointer: u32) -> u32 {
        BUFFERS.with_borrow_mut(|buffers| u32::from(buffers.inputs.remove(&pointer).is_some()))
    }

    fn operation_from(tag: u32) -> Option<Operation> {
        [Operation::Parse, Operation::Check, Operation::Run]
            .get(tag as usize)
            .copied()
    }

    fn invalid_operation() -> String {
        api_error_json(
            "invalid_operation",
            "The operation must be parse, check or run",
        )
    }

    /// Look up a registered input of exactly `length` bytes, run `body`
    /// on it and register the JSON it returns as a result handle.
    fn execute_with(pointer: u32, length: u32, body: impl FnOnce(&[u8]) -> String) -> u32 {
        BUFFERS.with_borrow_mut(|buffers| {
            if buffers.results.len() >= MAX_HANDLES {
                return 0;
            }
            let result = match buffers
                .inputs
                .get(&pointer)
                .filter(|input| input.length == length)
            {
                None => api_error_json(
                    "invalid_buffer",
                    "The input buffer or length is not registered",
                ),
                Some(input) => body(&input.bytes[..length as usize]),
            };
            let handle = loop {
                buffers.next = buffers.next.wrapping_add(1).max(1);
                if !buffers.results.contains_key(&buffers.next) {
                    break buffers.next;
                }
            };
            buffers
                .results
                .insert(handle, result.into_bytes().into_boxed_slice());
            handle
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_execute(
        pointer: u32,
        length: u32,
        operation: u32,
        seed_lo: u32,
        seed_hi: u32,
    ) -> u32 {
        let seed = (u64::from(seed_hi) << 32) | u64::from(seed_lo);
        execute_with(pointer, length, |bytes| match std::str::from_utf8(bytes) {
            Err(_) => api_error_json("invalid_utf8", "The source is not valid UTF-8"),
            Ok(source) => match operation_from(operation) {
                Some(operation) => evaluate(source, operation, seed).to_json(),
                None => invalid_operation(),
            },
        })
    }

    /// Revision 2: the input buffer holds a bundle in the
    /// [`decode_bundle`] encoding instead of one source.
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_execute_bundle(
        pointer: u32,
        length: u32,
        operation: u32,
        seed_lo: u32,
        seed_hi: u32,
    ) -> u32 {
        let seed = (u64::from(seed_hi) << 32) | u64::from(seed_lo);
        execute_with(pointer, length, |bytes| match operation_from(operation) {
            Some(operation) => evaluate_encoded_bundle(bytes, operation, seed),
            None => invalid_operation(),
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_result_ptr(handle: u32) -> u32 {
        BUFFERS.with_borrow(|buffers| {
            buffers
                .results
                .get(&handle)
                .map_or(0, |bytes| bytes.as_ptr() as u32)
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_result_len(handle: u32) -> u32 {
        BUFFERS.with_borrow(|buffers| {
            buffers
                .results
                .get(&handle)
                .map_or(0, |bytes| bytes.len() as u32)
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn e1647_result_free(handle: u32) -> u32 {
        BUFFERS.with_borrow_mut(|buffers| u32::from(buffers.results.remove(&handle).is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_strings_preserve_unicode_and_escape_control_characters() {
        assert_eq!(
            json_string("λ\t\n\r\u{1}\\\""),
            "\"λ\\t\\n\\r\\u0001\\\\\\\"\""
        );
    }
    #[test]
    fn imports_and_large_inputs_fail_explicitly() {
        assert_eq!(
            evaluate("import missing;", Operation::Run, 1)
                .error
                .unwrap()
                .0,
            "unsupported_import"
        );
        assert_eq!(
            evaluate(&" ".repeat(MAX_SOURCE_BYTES + 1), Operation::Parse, 1)
                .error
                .unwrap()
                .0,
            "input_limit"
        );
    }
    #[test]
    fn type_errors_prevent_execution_and_dut_failures_are_not_success() {
        let response = evaluate(
            "extend sys { run() is also { var x: int = \"bad\"; out(\"must not run\"); }; };",
            Operation::Run,
            1,
        );
        assert!(
            response
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "E0220")
        );
        assert!(response.output.is_empty());
        let response = evaluate(
            "extend sys { run() is also { check that FALSE; }; };",
            Operation::Run,
            1,
        );
        assert_eq!(response.dut_errors, 1);
        assert!(!response.ok());
    }
    #[test]
    fn oversized_results_are_replaced_with_a_bounded_error() {
        let mut response = evaluate("", Operation::Parse, 1);
        response.output = "x".repeat(MAX_RESULT_BYTES);
        let json = response.to_json();
        assert!(json.contains("result_limit"));
        assert!(json.len() < 512);
    }
}
