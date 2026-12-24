//! The project-owned coverage database format (`.ucd`), COV-11.
//!
//! This is NOT the vendor `ucd` format. That format is proprietary and is
//! neither read, written nor guessed here; interchange with vendor tools
//! is an explicit non-goal. The file is a plain-text, versioned database
//! defined by this crate (documented in `docs/COVERAGE_DATABASE.md`).
//!
//! Layout: one record per line, fields separated by a tab, with `\\`,
//! `\t`, `\n` and `\r` escaped inside fields.
//!
//! ```text
//! e1647-ucd<TAB>1
//! model<TAB><16 lowercase hex digits>
//! type<TAB>name
//! group<TAB>name<TAB>(-|=unit-instance)<TAB>samples
//! item<TAB>name<TAB>samples<TAB>ungradeable
//! bucket<TAB>label<TAB>lo<TAB>hi<TAB>hits
//! derived<TAB>name<TAB>samples
//! combo<TAB>label<TAB>hits
//! end
//! ```
//!
//! Output is deterministic: records follow the in-memory declaration
//! order and nothing time- or host-dependent is written. The `model`
//! line is an FNV-1a 64-bit fingerprint of the type-level schema (type,
//! group, item and derived-item names), so a database written for a
//! different model is rejected before any count is merged.

use super::{CoverGroupData, TypeCoverage};

/// The only format version this crate reads and writes.
pub const FORMAT_VERSION: u32 = 1;
const MAGIC: &str = "e1647-ucd";

/// A database failure: a diagnostic code and a precise message.
///
/// Codes: E0660 malformed or unsupported file, E0661 model fingerprint
/// mismatch, E0662 structural mismatch while merging, E0663 file I/O
/// failure, E0664 file I/O unavailable (wasm).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UcdError {
    pub code: &'static str,
    pub message: String,
}

fn fail<T>(code: &'static str, message: impl Into<String>) -> Result<T, UcdError> {
    Err(UcdError {
        code,
        message: message.into(),
    })
}

/// One parsed database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UcdDatabase {
    pub model: u64,
    types: Vec<UcdType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UcdType {
    name: String,
    groups: Vec<UcdGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UcdGroup {
    name: String,
    unit_instance: Option<String>,
    samples: u64,
    items: Vec<UcdItem>,
    derived: Vec<UcdDerived>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UcdItem {
    name: String,
    samples: u64,
    ungradeable: u64,
    buckets: Vec<(String, i128, i128, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UcdDerived {
    name: String,
    samples: u64,
    combos: Vec<(String, u64)>,
}

fn is_schema_group(group: &CoverGroupData) -> bool {
    group.unit_instance.is_none()
}

/// The model fingerprint of a coverage state: FNV-1a 64 over the
/// type-level schema names. Counts and per-instance groups are not part
/// of it.
pub fn model_fingerprint(coverage: &[TypeCoverage]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |text: &str| {
        for byte in text.bytes().chain(std::iter::once(0xff)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for entry in coverage {
        feed("type");
        feed(&entry.type_name);
        for group in entry.groups.iter().filter(|g| is_schema_group(g)) {
            feed("group");
            feed(&group.name);
            for item in &group.items {
                feed("item");
                feed(&item.name);
            }
            for derived in &group.derived {
                feed("derived");
                feed(&derived.name);
            }
        }
    }
    hash
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(field: &str, line: usize) -> Result<String, UcdError> {
    let mut out = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            _ => return fail("E0660", format!("line {line}: invalid escape sequence")),
        }
    }
    Ok(out)
}

/// Serialize a coverage state to the database text.
pub fn write_string(coverage: &[TypeCoverage]) -> String {
    let mut out = String::new();
    out.push_str(&format!("{MAGIC}\t{FORMAT_VERSION}\n"));
    out.push_str(&format!("model\t{:016x}\n", model_fingerprint(coverage)));
    for entry in coverage {
        out.push_str(&format!("type\t{}\n", escape(&entry.type_name)));
        for group in &entry.groups {
            let unit = match &group.unit_instance {
                None => "-".to_string(),
                Some(path) => format!("={}", escape(path)),
            };
            out.push_str(&format!(
                "group\t{}\t{unit}\t{}\n",
                escape(&group.name),
                group.samples
            ));
            for item in &group.items {
                out.push_str(&format!(
                    "item\t{}\t{}\t{}\n",
                    escape(&item.name),
                    item.samples,
                    item.ungradeable_hits
                ));
                for bucket in &item.buckets {
                    out.push_str(&format!(
                        "bucket\t{}\t{}\t{}\t{}\n",
                        escape(&bucket.label),
                        bucket.lo,
                        bucket.hi,
                        bucket.hits
                    ));
                }
            }
            for derived in &group.derived {
                out.push_str(&format!(
                    "derived\t{}\t{}\n",
                    escape(&derived.name),
                    derived.samples
                ));
                for (label, hits) in &derived.combos {
                    out.push_str(&format!("combo\t{}\t{hits}\n", escape(label)));
                }
            }
        }
    }
    out.push_str("end\n");
    out
}

fn number<T: std::str::FromStr>(field: &str, what: &str, line: usize) -> Result<T, UcdError> {
    match field.parse() {
        Ok(value) => Ok(value),
        Err(_) => fail("E0660", format!("line {line}: invalid {what} '{field}'")),
    }
}

fn fields<'a>(
    parts: &'a [&'a str],
    count: usize,
    record: &str,
    line: usize,
) -> Result<&'a [&'a str], UcdError> {
    if parts.len() != count {
        return fail(
            "E0660",
            format!(
                "line {line}: '{record}' record has {} fields, expected {count}",
                parts.len()
            ),
        );
    }
    Ok(parts)
}

/// Parse database text. Validates the magic, the version, the `model`
/// line and the closing `end` record (a truncated file is rejected).
pub fn parse(text: &str) -> Result<UcdDatabase, UcdError> {
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
    let Some((_, header)) = lines.next() else {
        return fail("E0660", "empty coverage database (missing header)");
    };
    let header: Vec<&str> = header.split('\t').collect();
    if header.first() != Some(&MAGIC) {
        return fail(
            "E0660",
            format!("not an e1647 coverage database: line 1 must start with '{MAGIC}'"),
        );
    }
    let version = fields(&header, 2, "header", 1)?[1];
    if version != FORMAT_VERSION.to_string() {
        return fail(
            "E0660",
            format!(
                "unsupported coverage database version '{version}' (this build reads version {FORMAT_VERSION})"
            ),
        );
    }
    let Some((model_line, model)) = lines.next() else {
        return fail("E0660", "line 2: missing 'model' record");
    };
    let model: Vec<&str> = model.split('\t').collect();
    if model.first() != Some(&"model") {
        return fail("E0660", "line 2: expected 'model' record");
    }
    let model_text = fields(&model, 2, "model", model_line)?[1];
    let model = match u64::from_str_radix(model_text, 16) {
        Ok(value) if model_text.len() == 16 => value,
        _ => {
            return fail(
                "E0660",
                format!("line {model_line}: invalid model fingerprint '{model_text}'"),
            );
        }
    };
    let mut database = UcdDatabase {
        model,
        types: Vec::new(),
    };
    let mut ended = false;
    for (line, raw) in lines {
        if ended {
            return fail("E0660", format!("line {line}: data after the 'end' record"));
        }
        let parts: Vec<&str> = raw.split('\t').collect();
        match parts[0] {
            "end" => {
                fields(&parts, 1, "end", line)?;
                ended = true;
            }
            "type" => {
                let f = fields(&parts, 2, "type", line)?;
                database.types.push(UcdType {
                    name: unescape(f[1], line)?,
                    groups: Vec::new(),
                });
            }
            "group" => {
                let f = fields(&parts, 4, "group", line)?;
                let unit_instance = match f[2] {
                    "-" => None,
                    text if text.starts_with('=') => Some(unescape(&text[1..], line)?),
                    other => {
                        return fail(
                            "E0660",
                            format!("line {line}: invalid unit-instance field '{other}'"),
                        );
                    }
                };
                let group = UcdGroup {
                    name: unescape(f[1], line)?,
                    unit_instance,
                    samples: number(f[3], "sample count", line)?,
                    items: Vec::new(),
                    derived: Vec::new(),
                };
                let Some(ty) = database.types.last_mut() else {
                    return fail("E0660", format!("line {line}: 'group' before any 'type'"));
                };
                ty.groups.push(group);
            }
            "item" => {
                let f = fields(&parts, 4, "item", line)?;
                let item = UcdItem {
                    name: unescape(f[1], line)?,
                    samples: number(f[2], "sample count", line)?,
                    ungradeable: number(f[3], "ungradeable count", line)?,
                    buckets: Vec::new(),
                };
                let Some(group) = last_group(&mut database) else {
                    return fail("E0660", format!("line {line}: 'item' before any 'group'"));
                };
                group.items.push(item);
            }
            "bucket" => {
                let f = fields(&parts, 5, "bucket", line)?;
                let bucket = (
                    unescape(f[1], line)?,
                    number(f[2], "bucket low bound", line)?,
                    number(f[3], "bucket high bound", line)?,
                    number(f[4], "hit count", line)?,
                );
                let Some(item) = last_group(&mut database).and_then(|g| g.items.last_mut()) else {
                    return fail("E0660", format!("line {line}: 'bucket' before any 'item'"));
                };
                item.buckets.push(bucket);
            }
            "derived" => {
                let f = fields(&parts, 3, "derived", line)?;
                let derived = UcdDerived {
                    name: unescape(f[1], line)?,
                    samples: number(f[2], "sample count", line)?,
                    combos: Vec::new(),
                };
                let Some(group) = last_group(&mut database) else {
                    return fail(
                        "E0660",
                        format!("line {line}: 'derived' before any 'group'"),
                    );
                };
                group.derived.push(derived);
            }
            "combo" => {
                let f = fields(&parts, 3, "combo", line)?;
                let combo = (unescape(f[1], line)?, number(f[2], "hit count", line)?);
                let Some(derived) = last_group(&mut database).and_then(|g| g.derived.last_mut())
                else {
                    return fail(
                        "E0660",
                        format!("line {line}: 'combo' before any 'derived'"),
                    );
                };
                derived.combos.push(combo);
            }
            other => {
                return fail("E0660", format!("line {line}: unknown record '{other}'"));
            }
        }
    }
    if !ended {
        return fail(
            "E0660",
            "truncated coverage database (missing 'end' record)",
        );
    }
    Ok(database)
}

fn last_group(database: &mut UcdDatabase) -> Option<&mut UcdGroup> {
    database
        .types
        .last_mut()
        .and_then(|ty| ty.groups.last_mut())
}

/// Merge a database into a coverage state: counts are added. The
/// database's model fingerprint must equal the state's (E0661), and every
/// type, group, item, bucket and derived item it names must exist in the
/// state (E0662). The merge is all-or-nothing: on error `coverage` is
/// unchanged.
pub fn merge_into(
    coverage: &mut Vec<TypeCoverage>,
    database: &UcdDatabase,
) -> Result<(), UcdError> {
    merge_impl(coverage, database, false).map(|_| ())
}

/// Like [`merge_into`], but a per-unit-instance group that is not in the
/// state yet (its unit instance does not exist) is not an error: it is
/// returned in a database of the deferred groups, to be merged again once
/// the instance exists (COV-14). Every other mismatch is still E0662, and
/// the merge stays all-or-nothing. The returned database is empty (see
/// [`UcdDatabase::is_empty`]) when nothing was deferred.
pub fn merge_available(
    coverage: &mut Vec<TypeCoverage>,
    database: &UcdDatabase,
) -> Result<UcdDatabase, UcdError> {
    merge_impl(coverage, database, true)
}

impl UcdDatabase {
    /// True when the database names no group at all.
    pub fn is_empty(&self) -> bool {
        self.types.iter().all(|ty| ty.groups.is_empty())
    }

    /// The `type.group[unit instance]` names of the groups it holds.
    pub fn group_names(&self) -> Vec<String> {
        self.types
            .iter()
            .flat_map(|ty| {
                ty.groups
                    .iter()
                    .map(move |group| match &group.unit_instance {
                        Some(unit) => {
                            format!("{}.{} for unit instance '{unit}'", ty.name, group.name)
                        }
                        None => format!("{}.{}", ty.name, group.name),
                    })
            })
            .collect()
    }
}

fn merge_impl(
    coverage: &mut Vec<TypeCoverage>,
    database: &UcdDatabase,
    defer_instances: bool,
) -> Result<UcdDatabase, UcdError> {
    let have = model_fingerprint(coverage);
    if have != database.model {
        return fail(
            "E0661",
            format!(
                "coverage database model fingerprint {:016x} does not match this run's model {have:016x}",
                database.model
            ),
        );
    }
    let mut merged = coverage.clone();
    let mut deferred = UcdDatabase {
        model: database.model,
        types: Vec::new(),
    };
    for ty in &database.types {
        let Some(entry) = merged.iter_mut().find(|e| e.type_name == ty.name) else {
            return fail("E0662", format!("type '{}' is not in this run", ty.name));
        };
        for group in &ty.groups {
            let Some(target) = entry
                .groups
                .iter_mut()
                .find(|g| g.name == group.name && g.unit_instance == group.unit_instance)
            else {
                if defer_instances && group.unit_instance.is_some() {
                    match deferred.types.last_mut() {
                        Some(last) if last.name == ty.name => last.groups.push(group.clone()),
                        _ => deferred.types.push(UcdType {
                            name: ty.name.clone(),
                            groups: vec![group.clone()],
                        }),
                    }
                    continue;
                }
                let place = group
                    .unit_instance
                    .as_deref()
                    .map(|u| format!(" for unit instance '{u}'"))
                    .unwrap_or_default();
                return fail(
                    "E0662",
                    format!(
                        "group '{}.{}'{place} is not in this run",
                        ty.name, group.name
                    ),
                );
            };
            let path = format!("{}.{}", ty.name, group.name);
            target.samples = target.samples.saturating_add(group.samples);
            for item in &group.items {
                let Some(slot) = target.items.iter_mut().find(|i| i.name == item.name) else {
                    return fail(
                        "E0662",
                        format!("item '{path}.{}' is not in this run", item.name),
                    );
                };
                slot.samples = slot.samples.saturating_add(item.samples);
                slot.ungradeable_hits = slot.ungradeable_hits.saturating_add(item.ungradeable);
                for (label, lo, hi, hits) in &item.buckets {
                    let Some(bucket) = slot
                        .buckets
                        .iter_mut()
                        .find(|b| b.label == *label && b.lo == *lo && b.hi == *hi)
                    else {
                        return fail(
                            "E0662",
                            format!(
                                "bucket '{label}' of '{path}.{}' is not in this run",
                                item.name
                            ),
                        );
                    };
                    bucket.hits = bucket.hits.saturating_add(*hits);
                }
            }
            for derived in &group.derived {
                let Some(slot) = target.derived.iter_mut().find(|d| d.name == derived.name) else {
                    return fail(
                        "E0662",
                        format!("derived item '{path}.{}' is not in this run", derived.name),
                    );
                };
                slot.samples = slot.samples.saturating_add(derived.samples);
                for (label, hits) in &derived.combos {
                    match slot.combos.iter_mut().find(|(l, _)| l == label) {
                        Some((_, existing)) => *existing = existing.saturating_add(*hits),
                        None => slot.combos.push((label.clone(), *hits)),
                    }
                }
            }
        }
    }
    *coverage = merged;
    Ok(deferred)
}

/// Write the database for `coverage` to `path`. The browser sandbox has
/// no file I/O: under wasm this returns E0664.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_file(path: &str, coverage: &[TypeCoverage]) -> Result<(), UcdError> {
    std::fs::write(path, write_string(coverage)).or_else(|error| {
        fail(
            "E0663",
            format!("cannot write coverage database '{path}': {error}"),
        )
    })
}

/// Read and parse the database at `path`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_file(path: &str) -> Result<UcdDatabase, UcdError> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) => fail(
            "E0663",
            format!("cannot read coverage database '{path}': {error}"),
        ),
    }
}

/// The E0664 error returned where file access does not exist (`wasm32`).
/// It is compiled on every target so the native tests exercise the exact
/// message; the `wasm32` stubs below only forward to it.
pub fn unavailable_error(action: &str, path: &str) -> UcdError {
    UcdError {
        code: "E0664",
        message: format!(
            "cannot {action} coverage database '{path}': file access is unavailable in the browser sandbox"
        ),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn write_file(path: &str, _coverage: &[TypeCoverage]) -> Result<(), UcdError> {
    Err(unavailable_error("write", path))
}

#[cfg(target_arch = "wasm32")]
pub fn read_file(path: &str) -> Result<UcdDatabase, UcdError> {
    Err(unavailable_error("read", path))
}
