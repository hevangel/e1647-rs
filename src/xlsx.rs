//! A small read-only `.xlsx` reader for the Excel table readers
//! (26.3 `excel_to_table`, 32.3 `read_table_from_excel`).
//!
//! An `.xlsx` workbook is a ZIP archive of XML parts. This module reads
//! just enough of both to return one worksheet as rows of cell text: the
//! ZIP central directory with stored or deflated members (RFC 1951), and
//! the workbook, relationship, shared-string and worksheet parts. No
//! styles are read, so dates and formatted numbers come back as their
//! stored numbers, and a formula yields its cached value. ZIP64,
//! encryption, the legacy binary `.xls` format and XML document type
//! declarations are refused. Every size is bounded.

use std::collections::BTreeMap;

/// Largest decompressed archive member.
const MEMBER_LIMIT: usize = 64 << 20;
/// Excel's own worksheet bounds.
const ROW_LIMIT: usize = 1_048_576;
const COLUMN_LIMIT: usize = 16_384;
/// Most cells one sheet may spread over, gaps included.
const CELL_LIMIT: usize = 4_000_000;

/// One worksheet row: its 1-based row number and the cells from column A.
pub(crate) type Row = (usize, Vec<String>);

/// The rows of worksheet `sheet`, in order. Rows absent from the file are
/// returned as empty rows, so that they end a table.
pub(crate) fn read_sheet(bytes: &[u8], sheet: &str) -> Result<Vec<Row>, String> {
    let archive = Archive::open(bytes)?;
    let workbook = archive.text("xl/workbook.xml")?;
    let mut relation = None;
    let mut names = Vec::new();
    for event in parse_xml(&workbook)? {
        if let Event::Start(element) = event
            && element.name == "sheet"
        {
            let name = element.attribute("name").unwrap_or_default();
            if name == sheet {
                relation = element.attribute("r:id");
            }
            names.push(name);
        }
    }
    let Some(relation) = relation else {
        return Err(format!(
            "no sheet '{sheet}' in the workbook (sheets: {})",
            names.join(", ")
        ));
    };
    let target = parse_xml(&archive.text("xl/_rels/workbook.xml.rels")?)?
        .into_iter()
        .find_map(|event| match event {
            Event::Start(element)
                if element.name == "Relationship"
                    && element.attribute("Id").as_ref() == Some(&relation) =>
            {
                element.attribute("Target")
            }
            _ => None,
        })
        .ok_or_else(|| format!("the workbook does not locate sheet '{sheet}'"))?;
    let part = match target.strip_prefix('/') {
        Some(absolute) => absolute.to_owned(),
        None => format!("xl/{target}"),
    };
    let shared = if archive.members.contains_key("xl/sharedStrings.xml") {
        shared_strings(&archive.text("xl/sharedStrings.xml")?)?
    } else {
        Vec::new()
    };
    sheet_rows(&archive.text(&part)?, &shared)
}

fn shared_strings(xml: &str) -> Result<Vec<String>, String> {
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut in_text = false;
    // Phonetic runs (`rPh`) annotate the text; they are not part of it.
    let mut phonetic = 0usize;
    for event in parse_xml(xml)? {
        match event {
            Event::Start(element) => match element.name.as_str() {
                "si" => current.clear(),
                "t" => in_text = phonetic == 0,
                "rPh" => phonetic += 1,
                _ => {}
            },
            Event::End(name) => match name.as_str() {
                "si" => strings.push(std::mem::take(&mut current)),
                "t" => in_text = false,
                "rPh" => phonetic = phonetic.saturating_sub(1),
                _ => {}
            },
            Event::Text(text) => {
                if in_text {
                    current.push_str(&text);
                }
            }
        }
    }
    Ok(strings)
}

/// The 0-based column of a cell reference such as `AB12`.
fn column_of(reference: &str) -> Option<usize> {
    let mut column = 0usize;
    for letter in reference.chars().take_while(char::is_ascii_uppercase) {
        column = column * 26 + (letter as usize - 'A' as usize + 1);
        if column > COLUMN_LIMIT {
            return None;
        }
    }
    column.checked_sub(1)
}

fn sheet_rows(xml: &str, shared: &[String]) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut cells: Vec<String> = Vec::new();
    let mut number = 0usize;
    let mut total = 0usize;
    let mut column = 0usize;
    let mut next_column = 0usize;
    let mut kind = String::new();
    let mut value = String::new();
    // Inside `<v>`, or inside a `<t>` of an inline string.
    let mut in_value = false;
    for event in parse_xml(xml)? {
        match event {
            Event::Start(element) => match element.name.as_str() {
                "row" => {
                    let next = match element.attribute("r") {
                        Some(text) => text
                            .parse::<usize>()
                            .map_err(|_| format!("bad row number '{text}'"))?,
                        None => number + 1,
                    };
                    if next <= number || next > ROW_LIMIT {
                        return Err(format!("row number {next} is out of order or too large"));
                    }
                    if number != 0 && next > number + 1 {
                        // One empty row stands for the whole gap: it is
                        // enough to end a table.
                        rows.push((number + 1, Vec::new()));
                    }
                    number = next;
                    next_column = 0;
                    cells.clear();
                }
                "c" => {
                    column = match element.attribute("r") {
                        Some(reference) => column_of(&reference)
                            .ok_or_else(|| format!("bad cell reference '{reference}'"))?,
                        None => next_column,
                    };
                    next_column = column + 1;
                    kind = element.attribute("t").unwrap_or_default();
                    value.clear();
                }
                "v" | "t" => in_value = true,
                _ => {}
            },
            Event::Text(text) => {
                if in_value {
                    value.push_str(&text);
                }
            }
            Event::End(name) => match name.as_str() {
                "v" | "t" => in_value = false,
                "c" => {
                    let text = match kind.as_str() {
                        "s" if !value.is_empty() => value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|index| shared.get(index))
                            .ok_or_else(|| format!("bad shared string index '{value}'"))?
                            .clone(),
                        "b" => if value.trim() == "1" { "TRUE" } else { "FALSE" }.to_owned(),
                        _ => std::mem::take(&mut value),
                    };
                    let text = text.trim();
                    if !text.is_empty() {
                        if column >= COLUMN_LIMIT {
                            return Err("too many columns".to_owned());
                        }
                        if column >= cells.len() {
                            total += column + 1 - cells.len();
                            if total > CELL_LIMIT {
                                return Err("the sheet is too large".to_owned());
                            }
                            cells.resize(column + 1, String::new());
                        }
                        cells[column] = text.to_owned();
                    }
                }
                "row" => rows.push((number, std::mem::take(&mut cells))),
                _ => {}
            },
        }
    }
    Ok(rows)
}

// ---------------------------------------------------------------------------
// XML: elements, attributes and text.
// ---------------------------------------------------------------------------

struct Element {
    /// The local name, without a namespace prefix.
    name: String,
    /// Attribute names as written (`r:id` keeps its prefix).
    attributes: Vec<(String, String)>,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<String> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
}

enum Event {
    Start(Element),
    End(String),
    Text(String),
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

fn unescape_xml(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        let end = rest.find(';').ok_or("unterminated XML entity")?;
        let entity = &rest[..end];
        out.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => entity
                .strip_prefix("#x")
                .map(|hex| u32::from_str_radix(hex, 16))
                .or_else(|| entity.strip_prefix('#').map(str::parse))
                .and_then(Result::ok)
                .and_then(char::from_u32)
                .ok_or_else(|| format!("unknown XML entity '&{entity};'"))?,
        });
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn parse_xml(xml: &str) -> Result<Vec<Event>, String> {
    const BROKEN: &str = "malformed XML";
    let mut events = Vec::new();
    let mut rest = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    while !rest.is_empty() {
        let Some(open) = rest.find('<') else {
            break;
        };
        if open > 0 {
            events.push(Event::Text(unescape_xml(&rest[..open])?));
        }
        rest = &rest[open..];
        if let Some(body) = rest.strip_prefix("<!--") {
            rest = &body[body.find("-->").ok_or(BROKEN)? + 3..];
        } else if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let end = body.find("]]>").ok_or(BROKEN)?;
            events.push(Event::Text(body[..end].to_owned()));
            rest = &body[end + 3..];
        } else if rest.starts_with("<!") {
            return Err("XML document type declarations are not supported".to_owned());
        } else if rest.starts_with("<?") {
            rest = &rest[rest.find("?>").ok_or(BROKEN)? + 2..];
        } else if let Some(body) = rest.strip_prefix("</") {
            let end = body.find('>').ok_or(BROKEN)?;
            events.push(Event::End(local_name(body[..end].trim())));
            rest = &body[end + 1..];
        } else {
            // The tag ends at the first `>` outside a quoted value.
            let mut quote = None;
            let mut end = None;
            for (position, c) in rest.char_indices().skip(1) {
                match quote {
                    Some(open) if c == open => quote = None,
                    Some(_) => {}
                    None if c == '"' || c == '\'' => quote = Some(c),
                    None if c == '>' => {
                        end = Some(position);
                        break;
                    }
                    None => {}
                }
            }
            let end = end.ok_or(BROKEN)?;
            let tag = &rest[1..end];
            let empty = tag.ends_with('/');
            let tag = tag.strip_suffix('/').unwrap_or(tag);
            let name_end = tag.find(char::is_whitespace).unwrap_or(tag.len());
            let name = local_name(&tag[..name_end]);
            let mut attributes = Vec::new();
            let mut list = tag[name_end..].trim_start();
            while !list.is_empty() {
                let (key, after) = list.split_once('=').ok_or(BROKEN)?;
                let after = after.trim_start();
                let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
                let quote = quote.ok_or(BROKEN)?;
                let (value, tail) = after[1..].split_once(quote).ok_or(BROKEN)?;
                attributes.push((key.trim().to_owned(), unescape_xml(value)?));
                list = tail.trim_start();
            }
            events.push(Event::Start(Element {
                name: name.clone(),
                attributes,
            }));
            if empty {
                events.push(Event::End(name));
            }
            rest = &rest[end + 1..];
        }
    }
    Ok(events)
}

// ---------------------------------------------------------------------------
// ZIP (PKWARE APPNOTE: end record, central directory, local headers).
// ---------------------------------------------------------------------------

const DAMAGED: &str = "damaged ZIP archive";

struct Member {
    flags: u16,
    method: u16,
    checksum: u32,
    compressed: usize,
    size: usize,
    header: usize,
}

struct Archive<'a> {
    bytes: &'a [u8],
    members: BTreeMap<String, Member>,
}

fn field<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], String> {
    at.checked_add(N)
        .and_then(|end| bytes.get(at..end))
        .and_then(|slice| slice.try_into().ok())
        .ok_or_else(|| DAMAGED.to_owned())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    field(bytes, at).map(u16::from_le_bytes)
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    field(bytes, at).map(u32::from_le_bytes)
}

impl<'a> Archive<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, String> {
        // The end record is 22 bytes plus a comment of at most 65535.
        let end = (bytes.len().saturating_sub(22 + 0xffff)..=bytes.len().saturating_sub(22))
            .rev()
            .find(|&at| bytes[at..].starts_with(b"PK\x05\x06"))
            .ok_or("not an .xlsx (ZIP) workbook")?;
        let count = u16_at(bytes, end + 10)?;
        let mut at = u32_at(bytes, end + 16)? as usize;
        if count == 0xffff || at == 0xffff_ffff {
            return Err("ZIP64 archives are not supported".to_owned());
        }
        let mut members = BTreeMap::new();
        for _ in 0..count {
            if field::<4>(bytes, at)? != *b"PK\x01\x02" {
                return Err(DAMAGED.to_owned());
            }
            let name_length = usize::from(u16_at(bytes, at + 28)?);
            let skip = usize::from(u16_at(bytes, at + 30)?) + usize::from(u16_at(bytes, at + 32)?);
            let name = bytes.get(at + 46..at + 46 + name_length).ok_or(DAMAGED)?;
            members.insert(
                String::from_utf8_lossy(name).into_owned(),
                Member {
                    flags: u16_at(bytes, at + 8)?,
                    method: u16_at(bytes, at + 10)?,
                    checksum: u32_at(bytes, at + 16)?,
                    compressed: u32_at(bytes, at + 20)? as usize,
                    size: u32_at(bytes, at + 24)? as usize,
                    header: u32_at(bytes, at + 42)? as usize,
                },
            );
            at += 46 + name_length + skip;
        }
        Ok(Self { bytes, members })
    }

    fn text(&self, name: &str) -> Result<String, String> {
        let member = self
            .members
            .get(name)
            .ok_or_else(|| format!("the workbook has no part '{name}'"))?;
        if member.flags & 1 != 0 {
            return Err("encrypted workbooks are not supported".to_owned());
        }
        if member.size > MEMBER_LIMIT {
            return Err(format!("part '{name}' is larger than 64 MiB"));
        }
        let header = member.header;
        if field::<4>(self.bytes, header)? != *b"PK\x03\x04" {
            return Err(DAMAGED.to_owned());
        }
        let start = header
            + 30
            + usize::from(u16_at(self.bytes, header + 26)?)
            + usize::from(u16_at(self.bytes, header + 28)?);
        let data = start
            .checked_add(member.compressed)
            .and_then(|end| self.bytes.get(start..end))
            .ok_or(DAMAGED)?;
        let out = match member.method {
            0 => data.to_vec(),
            8 => inflate(data, member.size)?,
            other => return Err(format!("unsupported ZIP compression method {other}")),
        };
        if out.len() != member.size || crc32(&out) != member.checksum {
            return Err(format!("part '{name}' fails its length or CRC check"));
        }
        String::from_utf8(out).map_err(|_| format!("part '{name}' is not UTF-8"))
    }
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

// ---------------------------------------------------------------------------
// DEFLATE (RFC 1951).
// ---------------------------------------------------------------------------

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> Result<u32, String> {
        let mut value = 0;
        for shift in 0..count {
            let byte = self.data.get(self.at / 8).ok_or("truncated deflate data")?;
            value |= u32::from((byte >> (self.at % 8)) & 1) << shift;
            self.at += 1;
        }
        Ok(value)
    }
}

/// A canonical Huffman code: the number of codes of each length and the
/// symbols in code order (3.2.2).
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Self {
        let mut counts = [0u16; 16];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let symbols = (1..16u8)
            .flat_map(|wanted| {
                lengths
                    .iter()
                    .enumerate()
                    .filter(move |&(_, &length)| length == wanted)
                    .map(|(symbol, _)| symbol as u16)
            })
            .collect();
        Self { counts, symbols }
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0u32, 0u32, 0u32);
        for length in 1..16 {
            code |= bits.take(1)?;
            let count = u32::from(self.counts[length]);
            if code < first + count {
                return self
                    .symbols
                    .get((index + code - first) as usize)
                    .copied()
                    .ok_or_else(|| "bad deflate code".to_owned());
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("bad deflate code".to_owned())
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The literal/length and distance codes of a dynamic block (3.2.7).
fn dynamic_codes(bits: &mut Bits) -> Result<(Huffman, Huffman), String> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let codes = bits.take(4)? as usize + 4;
    let mut code_lengths = [0u8; 19];
    for &position in CODE_ORDER.iter().take(codes) {
        code_lengths[position] = bits.take(3)? as u8;
    }
    let code = Huffman::new(&code_lengths);
    let mut lengths = Vec::with_capacity(literals + distances);
    while lengths.len() < literals + distances {
        let symbol = code.decode(bits)?;
        let (value, repeat) = match symbol {
            0..=15 => (symbol as u8, 1),
            16 => (
                *lengths.last().ok_or("bad deflate repeat")?,
                3 + bits.take(2)?,
            ),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend(std::iter::repeat_n(value, repeat as usize));
    }
    if lengths.len() != literals + distances {
        return Err("bad deflate repeat".to_owned());
    }
    Ok((
        Huffman::new(&lengths[..literals]),
        Huffman::new(&lengths[literals..]),
    ))
}

fn fixed_codes() -> (Huffman, Huffman) {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    (Huffman::new(&lengths), Huffman::new(&[5u8; 30]))
}

/// Decompress raw deflate data into at most `limit` bytes.
fn inflate(data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    const TOO_LONG: &str = "deflate data is longer than declared";
    let mut bits = Bits { data, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                let start = bits.at.div_ceil(8);
                let length = usize::from(u16_at(data, start)?);
                if u16_at(data, start + 2)? != !(length as u16) {
                    return Err("bad stored deflate block".to_owned());
                }
                let block = data
                    .get(start + 4..start + 4 + length)
                    .ok_or("truncated deflate data")?;
                if out.len() + length > limit {
                    return Err(TOO_LONG.to_owned());
                }
                out.extend_from_slice(block);
                bits.at = (start + 4 + length) * 8;
            }
            kind @ (1 | 2) => {
                let (literal, distance) = if kind == 1 {
                    fixed_codes()
                } else {
                    dynamic_codes(&mut bits)?
                };
                loop {
                    let symbol = literal.decode(&mut bits)?;
                    if symbol == 256 {
                        break;
                    }
                    if symbol < 256 {
                        out.push(symbol as u8);
                    } else {
                        let index = usize::from(symbol - 257);
                        let base = *LENGTH_BASE.get(index).ok_or("bad deflate length")?;
                        let length =
                            usize::from(base) + bits.take(u32::from(LENGTH_EXTRA[index]))? as usize;
                        let index = usize::from(distance.decode(&mut bits)?);
                        let base = *DISTANCE_BASE.get(index).ok_or("bad deflate distance")?;
                        let back = usize::from(base)
                            + bits.take(u32::from(DISTANCE_EXTRA[index]))? as usize;
                        let from = out.len().checked_sub(back).ok_or("bad deflate distance")?;
                        // The copy may overlap its own output.
                        for position in from..from + length {
                            out.push(out[position]);
                        }
                    }
                    if out.len() > limit {
                        return Err(TOO_LONG.to_owned());
                    }
                }
            }
            _ => return Err("bad deflate block type".to_owned()),
        }
        if last {
            return Ok(out);
        }
    }
}
