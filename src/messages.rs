//! Message and recording configuration (STD-03, `set_config(message, ...)`).
//!
//! The `message` category of `set_config` (29.9) controls which
//! `message(level, ...)` actions (24.4.1) reach the run log, how they are
//! rendered and whether they are also recorded for library clients. The
//! standard leaves the option catalog to the implementation, so every
//! option here is an implementation decision. See
//! `docs/RUNTIME_CONFIG.md` for the accepted surface.

/// The verbosity threshold selected by `set_config(message, verbosity, ...)`.
/// A message at level `LOW`, `MEDIUM` or `HIGH` is admitted when the
/// threshold is at least as detailed as that level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MessageVerbosity {
    /// No leveled message is admitted.
    None,
    /// Only `LOW` messages.
    Low,
    /// `LOW` and `MEDIUM` messages.
    Medium,
    /// Every leveled message. The default, so a program that never calls
    /// `set_config(message, ...)` keeps printing every message.
    #[default]
    High,
}

impl MessageVerbosity {
    /// Parse a verbosity keyword.
    pub fn from_keyword(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    fn rank(self) -> i128 {
        match self {
            Self::None => 0,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        }
    }
}

/// One admitted message kept by `set_config(message, record, TRUE)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedMessage {
    /// The `LOW`/`MEDIUM`/`HIGH` level name, or `None` when the first
    /// argument of `message` was not a predefined level.
    pub level: Option<&'static str>,
    /// The rendered message text, without the level prefix.
    pub text: String,
}

/// The `message` configuration category plus the state it drives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageConfig {
    /// Verbosity threshold. Default `High`.
    pub verbosity: MessageVerbosity,
    /// Prefix each logged message with `[LOW] `, `[MEDIUM] ` or `[HIGH] `.
    /// Default `false`.
    pub show_level: bool,
    /// Write admitted messages to the run log. Default `true`.
    pub log: bool,
    /// Keep admitted messages in [`MessageConfig::recorded`]. Default
    /// `false`.
    pub record: bool,
    /// Admit at most this many messages; `None` is unlimited.
    pub max_count: Option<u64>,
    /// Admitted messages recorded while `record` was on.
    pub recorded: Vec<RecordedMessage>,
    /// Number of messages admitted so far (counted against `max_count`).
    pub admitted: u64,
    /// Messages dropped by the verbosity threshold or by `max_count`.
    pub suppressed: u64,
}

impl Default for MessageConfig {
    fn default() -> Self {
        Self {
            verbosity: MessageVerbosity::High,
            show_level: false,
            log: true,
            record: false,
            max_count: None,
            recorded: Vec::new(),
            admitted: 0,
            suppressed: 0,
        }
    }
}

/// The predefined level name for an evaluated first `message` argument
/// (`LOW` = 0, `MEDIUM` = 1, `HIGH` = 2).
pub fn level_name(level: i128) -> Option<&'static str> {
    match level {
        0 => Some("LOW"),
        1 => Some("MEDIUM"),
        2 => Some("HIGH"),
        _ => None,
    }
}

impl MessageConfig {
    /// Decide whether a message of `level` is admitted, and count it.
    /// The interpreter rejects a first argument that is not a predefined
    /// level (E0402) before calling this; a `None` level passed by a
    /// library client is not subject to the verbosity threshold, but still
    /// counts against `max_count`.
    pub fn admit(&mut self, level: Option<i128>) -> bool {
        let leveled = level.and_then(|value| level_name(value).map(|_| value));
        let by_verbosity = match leveled {
            Some(value) => self.verbosity.rank() > value,
            None => true,
        };
        let by_count = self.max_count.is_none_or(|max| self.admitted < max);
        if by_verbosity && by_count {
            self.admitted += 1;
            true
        } else {
            self.suppressed += 1;
            false
        }
    }

    /// Record an admitted message and return the log text when `log` is on
    /// (the text ends without a newline).
    pub fn emit(&mut self, level: Option<i128>, text: &str) -> Option<String> {
        let name = level.and_then(level_name);
        if self.record {
            self.recorded.push(RecordedMessage {
                level: name,
                text: text.to_owned(),
            });
        }
        if !self.log {
            return None;
        }
        Some(match (self.show_level, name) {
            (true, Some(name)) => format!("[{name}] {text}"),
            _ => text.to_owned(),
        })
    }
}
