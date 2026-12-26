//! Based numerals and MVL literals (LANG-01).
//!
//! A based literal is `[size]'<base><digits>` with base `b` (binary), `o`
//! (octal), `d` (decimal) or `h`/`x`/`f` (hexadecimal). Underscores in the
//! size or the digits are ignored. Binary, octal and hexadecimal digits may
//! also be the nine-state logic letters `x z u l h w n` (the letters name
//! the [`Mvl`] states `MVL_X`, `MVL_Z`, `MVL_U`, `MVL_L`, `MVL_H`, `MVL_W`
//! and `MVL_N`); one such letter stands for every bit of its digit.
//!
//! The rules here are implementation decisions of this tool, not quotations
//! of a standard:
//!
//! * A literal with no logic letter is an ordinary integer; the size only
//!   bounds it. A literal with a logic letter is an [`MvlVector`].
//! * A size of zero, a size above [`MAX_WIDTH`], a literal without digits and
//!   a digit that is not legal for the base are rejected (`E0500` to
//!   `E0503`).
//! * Digit bits above the size must all be `MVL_0`; any other excess would be
//!   truncation, which is rejected (`E0504`) instead of silently dropped.
//! * Digits shorter than the size are extended on the left with `MVL_0`
//!   (never with the unknown state of the leading digit).
//! * An unsized literal has the default width of [`DEFAULT_WIDTH`] bits, or
//!   the span of its significant digits when that is wider.
//! * Equality between two MVL vectors compares the nine states exactly, with
//!   no unknown propagation. Any other operation first needs every bit to be
//!   a known level (`MVL_0`, `MVL_1`, `MVL_L`, `MVL_H`); a vector with an
//!   `x`, `z`, `u`, `w` or `n` bit is rejected (`E0507`).
//! * `E0506` rejects an MVL vector used where an integer is required when it
//!   has an unknown bit in a context other than arithmetic (storage into an
//!   integer slot).
//! * MVL vectors cross the HDL port boundary (HDL-03): a port read of a
//!   signal wider than 32 bits or holding an X/Z bit yields a vector, and a
//!   port write of one goes to the bridge (see `docs/HDL_QUALIFICATION.md`).

use crate::hdl::Mvl;

/// Width of an unsized based literal when its digits fit.
pub const DEFAULT_WIDTH: usize = 32;
/// Largest accepted literal size in bits.
pub const MAX_WIDTH: usize = 4096;

/// A fixed-width vector of nine-state logic values, most significant bit
/// first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MvlVector {
    pub bits: Vec<Mvl>,
}

impl MvlVector {
    pub fn width(&self) -> usize {
        self.bits.len()
    }

    /// The unsigned integer the bits spell when every bit is a known level
    /// (`MVL_0`, `MVL_L`, `MVL_1`, `MVL_H`). Otherwise the index (from the
    /// most significant end) of the first unknown bit.
    pub fn known_value(&self) -> Result<u128, usize> {
        let mut value: u128 = 0;
        for (index, bit) in self.bits.iter().enumerate() {
            let level = bit.level().ok_or(index)?;
            value = value.checked_shl(1).unwrap_or(0) | u128::from(level);
        }
        Ok(value)
    }

    /// The `<width>'b<bits>` spelling, which parses back to the same value.
    pub fn render(&self) -> String {
        let digits: String = self.bits.iter().map(|bit| mvl_letter(*bit)).collect();
        format!("{}'b{digits}", self.bits.len())
    }
}

fn mvl_letter(state: Mvl) -> char {
    match state {
        Mvl::U => 'u',
        Mvl::X => 'x',
        Mvl::Zero => '0',
        Mvl::One => '1',
        Mvl::Z => 'z',
        Mvl::W => 'w',
        Mvl::L => 'l',
        Mvl::H => 'h',
        Mvl::N => 'n',
    }
}

fn logic_letter(c: char) -> Option<Mvl> {
    match c.to_ascii_lowercase() {
        'x' => Some(Mvl::X),
        'z' => Some(Mvl::Z),
        'u' => Some(Mvl::U),
        'l' => Some(Mvl::L),
        'h' => Some(Mvl::H),
        'w' => Some(Mvl::W),
        'n' => Some(Mvl::N),
        _ => None,
    }
}

/// A parsed based literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Based {
    /// No logic letter: an integer (`bits` is its value).
    Int(u128),
    /// At least one logic letter.
    Mvl(MvlVector),
}

/// Why a based literal was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumeralError {
    /// `E0500`: the size is zero.
    ZeroSize,
    /// `E0500`: the size is not a number or exceeds [`MAX_WIDTH`].
    BadSize(String),
    /// `E0501`: no digits follow the base.
    NoDigits,
    /// `E0502`: the base letter is not one of `b o d h x f`.
    BadBase(char),
    /// `E0503`: the digit is not legal for the base.
    BadDigit { digit: char, base: char },
    /// `E0504`: significant digits exceed the declared size.
    TooWide { significant: usize, size: usize },
    /// `E0505`: an integer literal is too large for a signed 128-bit value.
    DecimalOverflow,
}

impl NumeralError {
    pub fn code(&self) -> &'static str {
        match self {
            NumeralError::ZeroSize | NumeralError::BadSize(_) => "E0500",
            NumeralError::NoDigits => "E0501",
            NumeralError::BadBase(_) => "E0502",
            NumeralError::BadDigit { .. } => "E0503",
            NumeralError::TooWide { .. } => "E0504",
            NumeralError::DecimalOverflow => "E0505",
        }
    }

    pub fn message(&self, text: &str) -> String {
        match self {
            NumeralError::ZeroSize => format!("literal '{text}' has size zero"),
            NumeralError::BadSize(size) => {
                format!("literal '{text}' has an unsupported size '{size}' (1 to {MAX_WIDTH} bits)")
            }
            NumeralError::NoDigits => format!("literal '{text}' has no digits"),
            NumeralError::BadBase(base) => {
                format!("literal '{text}' has unknown base '{base}'")
            }
            NumeralError::BadDigit { digit, base } => {
                let kind = if logic_letter(*digit).is_some() && base.eq_ignore_ascii_case(&'d') {
                    "MVL digits are not allowed in a decimal literal"
                } else {
                    "digit is not legal for the base"
                };
                format!("literal '{text}': '{digit}' is invalid: {kind}")
            }
            NumeralError::TooWide { significant, size } => format!(
                "literal '{text}' needs {significant} bits but its size is {size}; \
                 truncation is not performed"
            ),
            NumeralError::DecimalOverflow => {
                format!("literal '{text}' does not fit a signed 128-bit integer")
            }
        }
    }
}

/// Parse a sized or unsized based literal (`8'hFF`, `'b10x1`, `4'dz` is
/// rejected). Text without a `'` is [`NumeralError::NoDigits`]; callers
/// route only based literals here.
pub fn parse_based(text: &str) -> Result<Based, NumeralError> {
    let Some(quote) = text.find('\'') else {
        return Err(NumeralError::NoDigits);
    };
    let size_text: String = text[..quote].chars().filter(|c| *c != '_').collect();
    let size = if size_text.is_empty() {
        None
    } else {
        match size_text.parse::<usize>() {
            Ok(0) => return Err(NumeralError::ZeroSize),
            Ok(size) if size <= MAX_WIDTH => Some(size),
            _ => return Err(NumeralError::BadSize(size_text)),
        }
    };
    let mut rest = text[quote + 1..].chars();
    let base = rest.next().ok_or(NumeralError::NoDigits)?;
    let digits: Vec<char> = rest.filter(|c| *c != '_').collect();
    if digits.is_empty() {
        return Err(NumeralError::NoDigits);
    }
    let bits_per_digit = match base.to_ascii_lowercase() {
        'b' => 1,
        'o' => 3,
        'h' | 'x' | 'f' => 4,
        'd' => return parse_decimal(&digits, size, text),
        other => return Err(NumeralError::BadBase(other)),
    };
    let mut bits: Vec<Mvl> = Vec::with_capacity(digits.len() * bits_per_digit);
    let mut has_logic = false;
    for digit in digits {
        if let Some(state) = logic_letter(digit) {
            has_logic = true;
            bits.extend(std::iter::repeat_n(state, bits_per_digit));
            continue;
        }
        let value = digit
            .to_digit(16)
            .filter(|value| *value < (1 << bits_per_digit))
            .ok_or(NumeralError::BadDigit { digit, base })?;
        for shift in (0..bits_per_digit).rev() {
            bits.push(if (value >> shift) & 1 == 1 {
                Mvl::One
            } else {
                Mvl::Zero
            });
        }
    }
    let leading = bits.iter().take_while(|bit| **bit == Mvl::Zero).count();
    let significant = (bits.len() - leading).max(1);
    let width = fit_width(significant, size)?;
    if !has_logic {
        if significant > 127 {
            return Err(NumeralError::DecimalOverflow);
        }
        let value = bits
            .iter()
            .fold(0u128, |acc, bit| (acc << 1) | u128::from(*bit == Mvl::One));
        return Ok(Based::Int(value));
    }
    let tail = &bits[bits.len() - significant..];
    let mut vector = vec![Mvl::Zero; width - significant];
    vector.extend_from_slice(tail);
    Ok(Based::Mvl(MvlVector { bits: vector }))
}

fn fit_width(significant: usize, size: Option<usize>) -> Result<usize, NumeralError> {
    match size {
        Some(size) if significant > size => Err(NumeralError::TooWide { significant, size }),
        Some(size) => Ok(size),
        None => Ok(significant.max(DEFAULT_WIDTH)),
    }
}

fn parse_decimal(digits: &[char], size: Option<usize>, _text: &str) -> Result<Based, NumeralError> {
    let mut value: u128 = 0;
    for digit in digits {
        let Some(d) = digit.to_digit(10) else {
            return Err(NumeralError::BadDigit {
                digit: *digit,
                base: 'd',
            });
        };
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(u128::from(d)))
            .ok_or(NumeralError::DecimalOverflow)?;
    }
    let significant = ((128 - value.leading_zeros()) as usize).max(1);
    fit_width(significant, size)?;
    if significant > 127 {
        return Err(NumeralError::DecimalOverflow);
    }
    Ok(Based::Int(value))
}
