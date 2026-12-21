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
//! [`PatternError::Unsupported`]. The `$0`–`$N` sub-match variables a
//! successful match sets are not implemented: only the boolean result is
//! computed.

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

/// Evaluate `text ~ pattern`.
pub(crate) fn string_match(text: &str, pattern: &str) -> Result<bool, PatternError> {
    let mut program = Vec::new();
    let text: Vec<char> = if is_awk(pattern) {
        let body: Vec<char> = pattern[1..pattern.len() - 1].chars().collect();
        let node = Parser {
            chars: &body,
            pos: 0,
        }
        .parse()?;
        compile(&node, &mut program)?;
        text.chars().collect()
    } else {
        compile(&native(&pattern.to_lowercase()), &mut program)?;
        text.to_lowercase().chars().collect()
    };
    program.push(Inst::Match);
    Ok(search(&program, &text))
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
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
}

/// Translate a (lowercased) native pattern into an anchored expression.
fn native(pattern: &str) -> Node {
    let chars: Vec<char> = pattern.chars().collect();
    let mut nodes = vec![Node::Start];
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if chars[i..].starts_with(&['.', '.', '.']) {
            nodes.push(Node::Repeat {
                node: Box::new(Node::Any),
                min: 0,
                max: None,
            });
            i += 3;
        } else if c == '*' {
            let mut set = Set::space();
            set.negated = true;
            nodes.push(Node::Repeat {
                node: Box::new(Node::Set(set)),
                min: 0,
                max: None,
            });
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
    Node::Concat(nodes)
}

/// Recursive-descent parser for the AWK-style expression body.
struct Parser<'p> {
    chars: &'p [char],
    pos: usize,
}

fn invalid(message: impl Into<String>) -> PatternError {
    PatternError::Invalid(message.into())
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse(mut self) -> Result<Node, PatternError> {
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
                let inner = self.alternation()?;
                if self.peek() != Some(')') {
                    return Err(invalid("unmatched '('"));
                }
                self.pos += 1;
                inner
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

/// Add `pc` and everything reachable from it without consuming a
/// character to `list`; return whether `Match` is reachable.
fn add_thread(
    program: &[Inst],
    list: &mut Vec<usize>,
    seen: &mut [bool],
    pc: usize,
    pos: usize,
    len: usize,
) -> bool {
    let mut stack = vec![pc];
    let mut matched = false;
    while let Some(pc) = stack.pop() {
        if seen[pc] {
            continue;
        }
        seen[pc] = true;
        match program[pc] {
            Inst::Split(a, b) => {
                stack.push(b);
                stack.push(a);
            }
            Inst::Jmp(target) => stack.push(target),
            Inst::Start => {
                if pos == 0 {
                    stack.push(pc + 1);
                }
            }
            Inst::End => {
                if pos == len {
                    stack.push(pc + 1);
                }
            }
            Inst::Match => matched = true,
            Inst::Char(_) | Inst::Any | Inst::Set(_) => list.push(pc),
        }
    }
    matched
}

/// Whether the program matches anywhere in `text`.
fn search(program: &[Inst], text: &[char]) -> bool {
    let len = text.len();
    let mut current = Vec::new();
    let mut seen = vec![false; program.len()];
    for pos in 0..=len {
        if add_thread(program, &mut current, &mut seen, 0, pos, len) {
            return true;
        }
        let Some(&c) = text.get(pos) else {
            break;
        };
        let mut next = Vec::new();
        seen.iter_mut().for_each(|flag| *flag = false);
        for &pc in &current {
            let advances = match &program[pc] {
                Inst::Char(expected) => *expected == c,
                Inst::Any => true,
                Inst::Set(set) => set.contains(c),
                _ => false,
            };
            if advances && add_thread(program, &mut next, &mut seen, pc + 1, pos + 1, len) {
                return true;
            }
        }
        current = next;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{PatternError, string_match};

    fn ok(text: &str, pattern: &str) -> bool {
        string_match(text, pattern).expect("pattern evaluates")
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
