//! String matching for the `~` / `!~` operators (clause 4.12).
//!
//! A pattern is either a native _e_ pattern (clause 4.12.2) or, when it is
//! delimited by slashes (`"/.../"`), an AWK-style regular expression
//! (clause 4.12.3). Both forms compile to one small Thompson NFA that is
//! simulated with state sets, so matching is linear in the text length for
//! a given pattern and never backtracks.
//!
//! Native patterns are case insensitive and match the whole string:
//!
//! - `...` matches any sequence of characters, white space included;
//! - `*` matches any sequence of non-white-space characters;
//! - a run of white space matches one or more white-space characters;
//! - every other character matches itself, ignoring case.
//!
//! AWK-style patterns are case sensitive and succeed when the expression
//! matches any substring of the text (anchor with `^` / `$`). The accepted
//! notation is the POSIX extended regular expression subset used by AWK:
//! literals, `.`, bracket expressions (`[a-z]`, `[^...]`, `[:class:]`),
//! grouping `( )`, alternation `|`, the quantifiers `*`, `+`, `?` and the
//! intervals `{n}`, `{n,}`, `{n,m}` (n, m at most 255), the anchors `^` and
//! `$`, and the backslash escapes of AWK (`\n`, `\t`, `\r`, `\f`, `\v`,
//! `\a`, `\b`, `\/`, `\"`, `\\`, and a backslash before any operator
//! character).
//!
//! Malformed expressions (an unmatched parenthesis, an unterminated
//! bracket expression, a quantifier with nothing to repeat, a malformed or
//! reversed interval, a reversed range, an unknown character class, an
//! empty group or alternative, a trailing backslash) are
//! [`PatternError::Invalid`]. Forms whose meaning is not pinned by this
//! implementation's references (other backslash escapes such as `\d` or
//! `\<`, equivalence classes `[=a=]` and collating symbols `[.a.]`) are
//! [`PatternError::Unsupported`].
//!
//! ## Captures (`$0`–`$N`)
//!
//! A successful match returns the captured texts, which the interpreter
//! exposes as the `$0`–`$N` variables. No standard text was available
//! when this was written, so the following reading is this
//! implementation's own and is not reference-qualified:
//!
//! - `$0` is the whole matched text. For a native pattern that is the
//!   whole string; for an AWK-style expression it is the matched
//!   substring.
//! - In a native pattern every `*` and every `...` is a capture, numbered
//!   `$1`, `$2`, ... from left to right. White-space runs and literal
//!   characters are not captures.
//! - In an AWK-style expression `$1`, `$2`, ... are the parenthesized
//!   groups, numbered by their opening parenthesis from left to right.
//!   A group inside a repetition captures its last iteration. A group
//!   that did not take part in the match captures the empty string.
//! - Captured text is the original text, in its original case, even
//!   though native matching ignores case.
//! - Which match is chosen: the leftmost starting position, then the
//!   longest match from that position (the POSIX overall rule). When
//!   several ways of matching give that same overall match, the
//!   captures follow the greedy-first priority of the expression: each
//!   repetition prefers one more iteration, and an alternation prefers its
//!   earlier branch. This is not the POSIX subexpression rule
//!   (leftmost-longest per subexpression); for example `"xaya" ~
//!   "...a..."` gives `$1 == "xay"` and `$2 == ""`.
//!
//! Captures come from the same single pass as the boolean result (a Pike
//! VM: the Thompson simulation with a capture-slot vector carried by each
//! thread). At most one thread exists per program instruction at each
//! text position, so the work is bounded by O(text length × program
//! length × capture slots), with the program length capped at
//! [`MAX_PROGRAM`]. Nothing backtracks.

/// Why a pattern could not be evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PatternError {
    /// The pattern is malformed.
    Invalid(String),
    /// The pattern uses a form this implementation does not evaluate.
    Unsupported(String),
}

/// Largest repetition count an interval may name (POSIX `RE_DUP_MAX`).
const MAX_REPEAT: u32 = 255;
/// Largest compiled program, bounding memory for nested intervals.
const MAX_PROGRAM: usize = 20_000;

/// Evaluate `text ~ pattern`. `Ok(None)` is no match; `Ok(Some(captures))`
/// is a match whose `captures[0]` is `$0` and `captures[i]` is `$i` (see
/// the module documentation for the capture rules).
pub(crate) fn string_match(text: &str, pattern: &str) -> Result<Option<Vec<String>>, PatternError> {
    let mut program = Vec::new();
    // `chars` is what the program runs over; `offsets[i]` is the byte
    // offset in `text` where `chars[i]` came from (plus `text.len()` at
    // the end), so captures can be cut from the original text.
    let mut chars = Vec::new();
    let mut offsets = Vec::new();
    let node;
    let groups;
    if is_awk(pattern) {
        let body: Vec<char> = pattern[1..pattern.len() - 1].chars().collect();
        let mut parser = Parser {
            chars: &body,
            pos: 0,
            groups: 0,
        };
        node = parser.parse()?;
        groups = parser.groups;
        for (offset, c) in text.char_indices() {
            chars.push(c);
            offsets.push(offset);
        }
    } else {
        (node, groups) = native(&pattern.to_lowercase());
        // Lowercase one character at a time so that every lowered
        // character keeps the offset of the character it came from.
        for (offset, c) in text.char_indices() {
            for lowered in c.to_lowercase() {
                chars.push(lowered);
                offsets.push(offset);
            }
        }
    }
    offsets.push(text.len());
    emit(&mut program, Inst::Save(0))?;
    compile(&node, &mut program)?;
    emit(&mut program, Inst::Save(1))?;
    program.push(Inst::Match);
    let Some(slots) = search(&program, &chars, 2 * (groups + 1)) else {
        return Ok(None);
    };
    let captures = slots
        .chunks(2)
        .map(|pair| match (pair[0], pair[1]) {
            (Some(start), Some(end)) if start <= end => {
                text[offsets[start]..offsets[end]].to_owned()
            }
            _ => String::new(),
        })
        .collect();
    Ok(Some(captures))
}

/// The capture index a `$N` variable name reads (`"$0"` is 0), or `None`
/// when `name` is not a capture variable. An index too large for `usize`
/// saturates; it names no capture either way.
pub(crate) fn capture_variable(name: &str) -> Option<usize> {
    let digits = name.strip_prefix('$')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(digits.parse().unwrap_or(usize::MAX))
}

/// Whether `pattern` selects AWK-style matching (`"/.../"`).
fn is_awk(pattern: &str) -> bool {
    pattern.len() >= 2 && pattern.starts_with('/') && pattern.ends_with('/')
}

/// A character set: a bracket expression or a native meta-character.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Set {
    negated: bool,
    items: Vec<SetItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetItem {
    Range(char, char),
    Class(CharClass),
}

/// The POSIX character classes of a bracket expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Alnum,
    Alpha,
    Blank,
    Cntrl,
    Digit,
    Graph,
    Lower,
    Print,
    Punct,
    Space,
    Upper,
    Xdigit,
}

impl CharClass {
    fn named(name: &str) -> Option<CharClass> {
        Some(match name {
            "alnum" => CharClass::Alnum,
            "alpha" => CharClass::Alpha,
            "blank" => CharClass::Blank,
            "cntrl" => CharClass::Cntrl,
            "digit" => CharClass::Digit,
            "graph" => CharClass::Graph,
            "lower" => CharClass::Lower,
            "print" => CharClass::Print,
            "punct" => CharClass::Punct,
            "space" => CharClass::Space,
            "upper" => CharClass::Upper,
            "xdigit" => CharClass::Xdigit,
            _ => return None,
        })
    }

    fn contains(self, c: char) -> bool {
        match self {
            CharClass::Alnum => c.is_ascii_alphanumeric(),
            CharClass::Alpha => c.is_ascii_alphabetic(),
            CharClass::Blank => c == ' ' || c == '\t',
            CharClass::Cntrl => c.is_ascii_control(),
            CharClass::Digit => c.is_ascii_digit(),
            CharClass::Graph => c.is_ascii_graphic(),
            CharClass::Lower => c.is_ascii_lowercase(),
            CharClass::Print => c.is_ascii_graphic() || c == ' ',
            CharClass::Punct => c.is_ascii_punctuation(),
            CharClass::Space => is_space(c),
            CharClass::Upper => c.is_ascii_uppercase(),
            CharClass::Xdigit => c.is_ascii_hexdigit(),
        }
    }
}

/// White space as the POSIX `space` class defines it.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

impl Set {
    fn contains(&self, c: char) -> bool {
        let hit = self.items.iter().any(|item| match *item {
            SetItem::Range(low, high) => low <= c && c <= high,
            SetItem::Class(class) => class.contains(c),
        });
        hit != self.negated
    }

    fn space() -> Set {
        Set {
            negated: false,
            items: vec![SetItem::Class(CharClass::Space)],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Char(char),
    Any,
    Set(Set),
    Start,
    End,
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    /// A capture: `$index` is the text the inner node matched.
    Group(usize, Box<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
}

/// Translate a (lowercased) native pattern into an anchored expression and
/// its capture count: each `*` and `...` is a capture, numbered from 1.
fn native(pattern: &str) -> (Node, usize) {
    let chars: Vec<char> = pattern.chars().collect();
    let mut nodes = vec![Node::Start];
    let mut groups = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if chars[i..].starts_with(&['.', '.', '.']) {
            groups += 1;
            nodes.push(Node::Group(
                groups,
                Box::new(Node::Repeat {
                    node: Box::new(Node::Any),
                    min: 0,
                    max: None,
                }),
            ));
            i += 3;
        } else if c == '*' {
            let mut set = Set::space();
            set.negated = true;
            groups += 1;
            nodes.push(Node::Group(
                groups,
                Box::new(Node::Repeat {
                    node: Box::new(Node::Set(set)),
                    min: 0,
                    max: None,
                }),
            ));
            i += 1;
        } else if is_space(c) {
            while i < chars.len() && is_space(chars[i]) {
                i += 1;
            }
            nodes.push(Node::Repeat {
                node: Box::new(Node::Set(Set::space())),
                min: 1,
                max: None,
            });
        } else {
            nodes.push(Node::Char(c));
            i += 1;
        }
    }
    nodes.push(Node::End);
    (Node::Concat(nodes), groups)
}

/// Recursive-descent parser for the AWK-style expression body.
struct Parser<'p> {
    chars: &'p [char],
    pos: usize,
    /// Groups opened so far; the next `(` is group `groups + 1`.
    groups: usize,
}

fn invalid(message: impl Into<String>) -> PatternError {
    PatternError::Invalid(message.into())
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse(&mut self) -> Result<Node, PatternError> {
        if self.chars.is_empty() {
            return Ok(Node::Concat(Vec::new()));
        }
        let node = self.alternation()?;
        if self.peek() == Some(')') {
            return Err(invalid("unmatched ')'"));
        }
        Ok(node)
    }

    fn alternation(&mut self) -> Result<Node, PatternError> {
        let mut branches = vec![self.concatenation()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.concatenation()?);
        }
        if branches.len() == 1 {
            Ok(branches.pop().expect("one branch"))
        } else {
            Ok(Node::Alt(branches))
        }
    }

    fn concatenation(&mut self) -> Result<Node, PatternError> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.quantified(atom)?);
        }
        if items.is_empty() {
            return Err(invalid("empty alternative or group"));
        }
        Ok(Node::Concat(items))
    }

    fn atom(&mut self) -> Result<Node, PatternError> {
        let c = self.peek().expect("caller checked");
        self.pos += 1;
        Ok(match c {
            '(' => {
                // Numbered by the opening parenthesis, before the groups
                // nested inside it.
                self.groups += 1;
                let index = self.groups;
                let inner = self.alternation()?;
                if self.peek() != Some(')') {
                    return Err(invalid("unmatched '('"));
                }
                self.pos += 1;
                Node::Group(index, Box::new(inner))
            }
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '[' => Node::Set(self.bracket()?),
            '\\' => Node::Char(self.escape()?),
            '*' | '+' | '?' | '{' => {
                return Err(invalid(format!("'{c}' has nothing to repeat")));
            }
            other => Node::Char(other),
        })
    }

    fn quantified(&mut self, mut node: Node) -> Result<Node, PatternError> {
        while let Some(c) = self.peek() {
            let (min, max) = match c {
                '*' => (0, None),
                '+' => (1, None),
                '?' => (0, Some(1)),
                '{' => {
                    // Leaves the position on the closing brace, which the
                    // shared step below consumes.
                    self.pos += 1;
                    self.interval()?
                }
                _ => break,
            };
            if matches!(node, Node::Start | Node::End) {
                return Err(invalid(format!("'{c}' has nothing to repeat")));
            }
            self.pos += 1;
            node = Node::Repeat {
                node: Box::new(node),
                min,
                max,
            };
        }
        Ok(node)
    }

    /// Parse `n}`, `n,}` or `n,m}` after `{`, leaving the position on the
    /// closing brace.
    fn interval(&mut self) -> Result<(u32, Option<u32>), PatternError> {
        let malformed = || invalid("malformed interval: expected {n}, {n,} or {n,m}");
        let min = self.number().ok_or_else(malformed)?;
        let max = match self.peek() {
            Some(',') => {
                self.pos += 1;
                if self.peek() == Some('}') {
                    None
                } else {
                    Some(self.number().ok_or_else(malformed)?)
                }
            }
            _ => Some(min),
        };
        if self.peek() != Some('}') {
            return Err(malformed());
        }
        if max.is_some_and(|max| max < min) {
            let max = max.unwrap_or(min);
            return Err(invalid(format!(
                "interval {{{min},{max}}} has its maximum below its minimum"
            )));
        }
        Ok((min, max))
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if start == self.pos {
            return None;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        match digits.parse::<u32>() {
            Ok(value) if value <= MAX_REPEAT => Some(value),
            _ => None,
        }
    }

    /// The character a backslash escape denotes.
    fn escape(&mut self) -> Result<char, PatternError> {
        let Some(c) = self.peek() else {
            return Err(invalid("trailing backslash"));
        };
        self.pos += 1;
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\x0c',
            'v' => '\x0b',
            'a' => '\x07',
            'b' => '\x08',
            '/' | '"' | '\\' | '.' | '[' | ']' | '(' | ')' | '*' | '+' | '?' | '{' | '}' | '|'
            | '^' | '$' | '-' => c,
            other => {
                return Err(PatternError::Unsupported(format!(
                    "the escape '\\{other}' is not supported"
                )));
            }
        })
    }

    /// Parse a bracket expression after `[`.
    fn bracket(&mut self) -> Result<Set, PatternError> {
        let unterminated = || invalid("unterminated bracket expression");
        let negated = self.peek() == Some('^');
        if negated {
            self.pos += 1;
        }
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return Err(unterminated());
            };
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            let low = match self.bracket_item()? {
                SetItem::Class(class) => {
                    items.push(SetItem::Class(class));
                    continue;
                }
                SetItem::Range(low, _) => low,
            };
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&c| c != ']') {
                self.pos += 1;
                let high = match self.bracket_item()? {
                    SetItem::Range(high, _) => high,
                    SetItem::Class(_) => {
                        return Err(invalid("a character class cannot end a range"));
                    }
                };
                if high < low {
                    return Err(invalid(format!("reversed range '{low}-{high}'")));
                }
                items.push(SetItem::Range(low, high));
            } else {
                items.push(SetItem::Range(low, low));
            }
        }
        Ok(Set { negated, items })
    }

    /// One bracket member: a character (as a one-character range) or a
    /// `[:class:]`.
    fn bracket_item(&mut self) -> Result<SetItem, PatternError> {
        let c = self
            .peek()
            .ok_or_else(|| invalid("unterminated bracket expression"))?;
        self.pos += 1;
        if c == '[' {
            match self.peek() {
                Some(':') => {
                    self.pos += 1;
                    let start = self.pos;
                    while self.peek().is_some_and(|c| c != ':') {
                        self.pos += 1;
                    }
                    let name: String = self.chars[start..self.pos].iter().collect();
                    if self.peek() != Some(':') || self.chars.get(self.pos + 1) != Some(&']') {
                        return Err(invalid("unterminated character class"));
                    }
                    self.pos += 2;
                    return CharClass::named(&name)
                        .map(SetItem::Class)
                        .ok_or_else(|| invalid(format!("unknown character class '[:{name}:]'")));
                }
                Some(kind @ ('=' | '.')) => {
                    return Err(PatternError::Unsupported(format!(
                        "'[{kind}...{kind}]' in a bracket expression is not supported"
                    )));
                }
                _ => {}
            }
        }
        let c = if c == '\\' { self.escape()? } else { c };
        Ok(SetItem::Range(c, c))
    }
}

#[derive(Debug, Clone)]
enum Inst {
    Char(char),
    Any,
    Set(Set),
    Start,
    End,
    Split(usize, usize),
    Jmp(usize),
    /// Record the current text position in capture slot `n` (group `n /
    /// 2`; even slots start a capture, odd slots end it).
    Save(usize),
    Match,
}

fn emit(program: &mut Vec<Inst>, inst: Inst) -> Result<usize, PatternError> {
    if program.len() >= MAX_PROGRAM {
        return Err(PatternError::Unsupported(
            "the pattern is too large to evaluate".to_owned(),
        ));
    }
    program.push(inst);
    Ok(program.len() - 1)
}

fn patch_split_exit(program: &mut [Inst], at: usize, target: usize) {
    if let Inst::Split(_, exit) = &mut program[at] {
        *exit = target;
    }
}

fn compile(node: &Node, program: &mut Vec<Inst>) -> Result<(), PatternError> {
    match node {
        Node::Char(c) => {
            emit(program, Inst::Char(*c))?;
        }
        Node::Any => {
            emit(program, Inst::Any)?;
        }
        Node::Set(set) => {
            emit(program, Inst::Set(set.clone()))?;
        }
        Node::Start => {
            emit(program, Inst::Start)?;
        }
        Node::End => {
            emit(program, Inst::End)?;
        }
        Node::Concat(nodes) => {
            for node in nodes {
                compile(node, program)?;
            }
        }
        Node::Group(index, inner) => {
            emit(program, Inst::Save(2 * index))?;
            compile(inner, program)?;
            emit(program, Inst::Save(2 * index + 1))?;
        }
        Node::Alt(branches) => {
            let mut jumps = Vec::new();
            for (index, branch) in branches.iter().enumerate() {
                if index + 1 < branches.len() {
                    let split = emit(program, Inst::Split(program.len() + 1, 0))?;
                    compile(branch, program)?;
                    jumps.push(emit(program, Inst::Jmp(0))?);
                    let next = program.len();
                    patch_split_exit(program, split, next);
                } else {
                    compile(branch, program)?;
                }
            }
            let end = program.len();
            for jump in jumps {
                program[jump] = Inst::Jmp(end);
            }
        }
        Node::Repeat { node, min, max } => {
            for _ in 0..*min {
                compile(node, program)?;
            }
            match max {
                None => {
                    let split = emit(program, Inst::Split(program.len() + 1, 0))?;
                    compile(node, program)?;
                    emit(program, Inst::Jmp(split))?;
                    let end = program.len();
                    patch_split_exit(program, split, end);
                }
                Some(max) => {
                    let mut splits = Vec::new();
                    for _ in *min..*max {
                        splits.push(emit(program, Inst::Split(program.len() + 1, 0))?);
                        compile(node, program)?;
                    }
                    let end = program.len();
                    for split in splits {
                        patch_split_exit(program, split, end);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Capture slots: text positions recorded by `Save`, `None` until set.
type Slots = Vec<Option<usize>>;

/// A simulation thread waiting on a character-consuming instruction.
struct Thread {
    pc: usize,
    slots: Slots,
}

/// Keep `candidate` as the best match if it starts further left, or at
/// the same start ends further right (leftmost, then longest). Ties keep
/// the earlier candidate, which has the higher priority.
fn consider(best: &mut Option<Slots>, candidate: &Slots) {
    let better = match best {
        None => true,
        Some(best) => candidate[0] < best[0] || (candidate[0] == best[0] && candidate[1] > best[1]),
    };
    if better {
        *best = Some(candidate.clone());
    }
}

/// Add `pc` and everything reachable from it without consuming a
/// character to `list`, in priority order, recording any match reached.
/// `seen` keeps only the first (highest-priority) thread per instruction.
fn add_thread(
    program: &[Inst],
    list: &mut Vec<Thread>,
    seen: &mut [bool],
    start: Thread,
    pos: usize,
    len: usize,
    best: &mut Option<Slots>,
) {
    let mut stack = vec![(start.pc, start.slots)];
    while let Some((pc, mut slots)) = stack.pop() {
        if seen[pc] {
            continue;
        }
        seen[pc] = true;
        match program[pc] {
            Inst::Split(a, b) => {
                stack.push((b, slots.clone()));
                stack.push((a, slots));
            }
            Inst::Jmp(target) => stack.push((target, slots)),
            Inst::Save(slot) => {
                slots[slot] = Some(pos);
                stack.push((pc + 1, slots));
            }
            Inst::Start => {
                if pos == 0 {
                    stack.push((pc + 1, slots));
                }
            }
            Inst::End => {
                if pos == len {
                    stack.push((pc + 1, slots));
                }
            }
            Inst::Match => consider(best, &slots),
            Inst::Char(_) | Inst::Any | Inst::Set(_) => list.push(Thread { pc, slots }),
        }
    }
}

/// The capture slots of the leftmost-longest match of the program in
/// `text`, or `None` when it matches nowhere.
///
/// The thread list stays ordered by start position (earlier starts
/// first, since a new start thread is appended after the surviving ones)
/// and, within one start, by priority. Deduplicating by instruction
/// therefore keeps the thread with the earliest start, which can only
/// lose to nothing: two threads on the same instruction at the same
/// position have the same possible futures.
fn search(program: &[Inst], text: &[char], slot_count: usize) -> Option<Slots> {
    let len = text.len();
    let mut best: Option<Slots> = None;
    let mut current = Vec::new();
    let mut seen = vec![false; program.len()];
    for pos in 0..=len {
        if best.is_none() {
            // No match yet: a match may still start here. Once one is
            // found, later starts can no longer be leftmost.
            let start = Thread {
                pc: 0,
                slots: vec![None; slot_count],
            };
            add_thread(program, &mut current, &mut seen, start, pos, len, &mut best);
        }
        if let Some(best) = &best {
            current.retain(|thread| thread.slots[0] <= best[0]);
        }
        let Some(&c) = text.get(pos) else {
            break;
        };
        if current.is_empty() && best.is_some() {
            break;
        }
        let mut next = Vec::new();
        seen.iter_mut().for_each(|flag| *flag = false);
        for thread in current {
            let advances = match &program[thread.pc] {
                Inst::Char(expected) => *expected == c,
                Inst::Any => true,
                Inst::Set(set) => set.contains(c),
                _ => false,
            };
            if advances {
                let thread = Thread {
                    pc: thread.pc + 1,
                    slots: thread.slots,
                };
                add_thread(
                    program,
                    &mut next,
                    &mut seen,
                    thread,
                    pos + 1,
                    len,
                    &mut best,
                );
            }
        }
        current = next;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::{PatternError, string_match};

    fn ok(text: &str, pattern: &str) -> bool {
        string_match(text, pattern)
            .expect("pattern evaluates")
            .is_some()
    }

    fn captures(text: &str, pattern: &str) -> Vec<String> {
        string_match(text, pattern)
            .expect("pattern evaluates")
            .expect("pattern matches")
    }

    #[test]
    fn native_captures() {
        assert_eq!(
            captures("Unit 7 Ready", "unit * ready"),
            ["Unit 7 Ready", "7"]
        );
        assert_eq!(captures("abc def", "* *"), ["abc def", "abc", "def"]);
        assert_eq!(captures("xaya", "...a..."), ["xaya", "xay", ""]);
        assert_eq!(captures("Core_Driver", "core*"), ["Core_Driver", "_Driver"]);
        assert_eq!(captures("hello", "hello"), ["hello"]);
        // Captures keep the original case, also across characters whose
        // lowercase form is longer.
        assert_eq!(captures("İx", "*x"), ["İx", "İ"]);
    }

    #[test]
    fn awk_captures() {
        assert_eq!(
            captures("status: ERR code=42", "/code=([0-9]+)/"),
            ["code=42", "42"]
        );
        // Leftmost, then longest.
        assert_eq!(captures("xabcabc", "/(abc)+/"), ["abcabc", "abc"]);
        assert_eq!(captures("abcd", "/b|bcd/"), ["bcd"]);
        assert_eq!(captures("abcd", "/a|ab|abc/"), ["abc"]);
        // Groups are numbered by their opening parenthesis.
        assert_eq!(
            captures("2024-05", "/^(([0-9]+)-([0-9]+))$/"),
            ["2024-05", "2024-05", "2024", "05"]
        );
        // A group that does not take part captures the empty string.
        assert_eq!(captures("b", "/(a)|b/"), ["b", ""]);
        // A repeated group captures its last iteration.
        assert_eq!(captures("abab", "/^(a|b){4}$/"), ["abab", "b"]);
        assert_eq!(captures("", "//"), [""]);
        // Linear time on the classic backtracking trap.
        let text = "a".repeat(2000);
        assert_eq!(captures(&text, "/^(a*)*$/")[0], text);
    }

    #[test]
    fn capture_variable_names() {
        use super::capture_variable;
        assert_eq!(capture_variable("$0"), Some(0));
        assert_eq!(capture_variable("$12"), Some(12));
        assert_eq!(capture_variable("$"), None);
        assert_eq!(capture_variable("p$"), None);
        assert_eq!(capture_variable("$1a"), None);
        assert_eq!(
            capture_variable("$99999999999999999999999"),
            Some(usize::MAX)
        );
    }

    #[test]
    fn native_meta_characters() {
        assert!(ok("Hello", "hello"));
        assert!(ok("blue_packet", "*packet"));
        assert!(!ok("blue packet", "*packet"));
        assert!(ok("blue packet", "...packet"));
        assert!(ok("a   b", "a b"));
        assert!(!ok("ab", "a b"));
        assert!(ok("", "*"));
        assert!(ok("x.y", "x.y"));
        assert!(!ok("xzy", "x.y"));
    }

    #[test]
    fn awk_expressions() {
        assert!(ok("xabbby", "/ab+/"));
        assert!(!ok("xay", "/ab+/"));
        assert!(!ok("ABB", "/ab+/"));
        assert!(ok("abc", "/^a.c$/"));
        assert!(!ok("zabc", "/^abc/"));
        assert!(ok("cat", "/dog|cat/"));
        assert!(ok("aaa", "/^a{3}$/"));
        assert!(!ok("aaaa", "/^a{2,3}$/"));
        assert!(ok("x9", "/[[:digit:]]/"));
        assert!(ok("a-b", "/a[-]b/"));
        assert!(ok("]", "/[]]/"));
        assert!(ok("a.b", "/a\\.b/"));
        assert!(!ok("axb", "/a\\.b/"));
        assert!(ok("anything", "//"));
        assert!(ok("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "/^(a*)*$/"));
    }

    #[test]
    fn awk_errors() {
        for pattern in [
            "/(a/", "/a)/", "/*a/", "/[ab/", "/a{3,1}/", "/a{x}/", "/[z-a]/",
        ] {
            assert!(
                matches!(string_match("a", pattern), Err(PatternError::Invalid(_))),
                "{pattern}"
            );
        }
        for pattern in ["/\\d/", "/[[=a=]]/"] {
            assert!(
                matches!(
                    string_match("a", pattern),
                    Err(PatternError::Unsupported(_))
                ),
                "{pattern}"
            );
        }
    }
}
