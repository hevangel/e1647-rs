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
//! * A literal with no logic letter is an ordinary integer (up to 127
//!   significant bits; a wider binary, octal or hexadecimal one is a vector
//!   of known bits); the size only bounds it. A literal with a logic letter is an [`MvlVector`].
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
//!
//! Vector operators (LANG-29), also implementation decisions of this tool:
//!
//! * **Bit order.** Bit 0 is the least significant (rightmost) bit. A slice
//!   `v[high:low]` and an index `v[i]` use that numbering; a slice has width
//!   `high - low + 1`, an index yields a one-bit vector. An index or slice
//!   outside `0 .. width` is `E0780`.
//! * **Bitwise `&`, `|`, `^`, `~`** on vectors work bit by bit with the nine
//!   state tables below and keep the width. The two operands of a binary
//!   operator must have the same width (`E0782`, also reported statically
//!   when both widths are known). A vector combined with a plain integer
//!   keeps the LANG-01 rule: the vector is read as an unsigned integer
//!   (`E0507` when a bit is unknown) and the result is an integer.
//! * **Nine-state tables.** Each input is first reduced: `MVL_0` and
//!   `MVL_L` are a weak or strong 0, `MVL_1` and `MVL_H` a 1, `MVL_U` stays
//!   uninitialised, and `MVL_X`, `MVL_Z`, `MVL_W`, `MVL_N` are unknown (`X`).
//!   `and`: a 0 on either side gives `0`; otherwise `U` on either side gives
//!   `U`; otherwise two 1s give `1`; otherwise `X`. `or`: a 1 on either side
//!   gives `1`; otherwise `U` gives `U`; two 0s give `0`; otherwise `X`.
//!   `xor`: `U` on either side gives `U`; otherwise an unknown gives `X`;
//!   otherwise the exclusive or. `not`: `0` gives `1`, `1` gives `0`, `U`
//!   stays `U`, anything else is `X`. A result bit is therefore always one of
//!   `MVL_0`, `MVL_1`, `MVL_U` or `MVL_X`; the `L`/`H` strengths are not
//!   preserved. These follow the conventional nine-value logic tables and
//!   are a documented choice, not a quotation of a standard.
//! * **Shifts** `<<` and `>>` by an integer keep the width and fill with
//!   `MVL_0`; a count of the width or more gives all zeros; a negative count
//!   is `E0780`.
//! * **Concatenation** `%{a, b, ...}` joins the operands with the first as
//!   the most significant. An operand needs a known width (`E0783`): an MVL
//!   vector, a sized based literal (read with its declared size), or a
//!   `bool` (one bit). A result wider than [`MAX_WIDTH`] is `E0784`.
//! * **Width on store.** A vector stored into an integer slot must have every
//!   bit above the slot's size equal to a known zero (`E0781`); the remaining
//!   bits must all be known levels (`E0506`). The size is the `bits: N`
//!   constant expression (integer literals, `define` names, `+ - * / % << >>`),
//!   otherwise 1 for `bit`, 4 for `nibble`, 8 for `byte`, 32 for `int` and
//!   `uint`, and 64 for `longint`, `longuint` and `time`; `bits: *` has no
//!   limit. A signed slot uses the same size and the vector stays unsigned.
//!   A width that is not a constant is `E0861`. The rule applies to variables,
//!   fields, parameters, return values, list elements (`add`, `add0`, `push`,
//!   `push0`, `insert`, element assignment, `resize` filler and whole-list
//!   stores) and through `type` aliases. A `numeric_type` slot takes the
//!   integer of a known vector through `numeric_from_int` (`E0507` when a
//!   bit is unknown). A literal that cannot fit is also reported before the
//!   run where the slot's declared type is known statically; every other
//!   value is checked at run time.
//! * **Unary `+` and `-`** read a vector as an unsigned integer, like any
//!   arithmetic, and yield an integer (`E0507` when a bit is unknown).
//! * **Casts.** `as_a` of a vector (or of a list holding vectors) applies the
//!   width-on-store rule to the target type and never truncates: a target that
//!   is not an integer, a numeric type or a list of those is `E0506`.
//! * **Assigning a part.** A bit `v[i]` or slice `v[high:low]` of a vector can
//!   be read but not assigned (`E0863`).
//! * **Vector and integer comparison.** `==`, `!=`, `<`, `<=`, `>`, `>=`
//!   between a vector and an integer compare unsigned integer values: the
//!   vector's width plays no part, and an unknown bit is `E0507`.
//! * **Reduction operators** (a prefix `&`, `|`, `^`, `~&`, `~|`, `~^` or
//!   `^~`) are a non-goal and report `E0860`: no lawful source available to
//!   this project defines them for `e`.
//! * **`typeof()`** of a literal with logic letters is `E0862`, since a
//!   vector has no declarable type name. A based literal without logic
//!   letters is an integer, so its `typeof()` is `int`.
//! * **Wide vectors.** A vector is a `Vec<Mvl>` of any width up to
//!   [`MAX_WIDTH`]; there is no 127-bit limit on the operations that act on
//!   bits (equality, bitwise, shifts, slices, concatenation, printing). A
//!   binary, octal or hexadecimal literal wider than 127 significant bits is
//!   an MVL vector of known bits; a decimal literal stays limited to 127
//!   bits (`E0505`). Arithmetic, ordering and storage into an integer slot
//!   need the value to fit 127 bits (`E0507` or `E0506`).

use std::collections::BTreeMap;

use crate::ast::{BinaryOp, Expr, ScalarBase, UnaryOp};
use crate::hdl::Mvl;

/// The size of an integer slot for the width check on store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotBits {
    /// `bits: *`.
    Unbounded,
    Bits(usize),
    /// A `bits:` expression that is not a constant.
    NotConstant,
}

/// The value of a constant integer expression, or `None`.
pub(crate) fn constant_int(
    expr: &Expr,
    defines: &BTreeMap<String, Expr>,
    depth: usize,
) -> Option<i128> {
    if depth > 64 {
        return None;
    }
    let value = |expr: &Expr| constant_int(expr, defines, depth + 1);
    match expr {
        Expr::IntLiteral { text, .. } => crate::interp::parse_int_literal(text),
        Expr::BitLiteral { text, .. } => match parse_based(text) {
            Ok(Based::Int(known)) => i128::try_from(known).ok(),
            _ => None,
        },
        Expr::Ident { name, .. } => value(defines.get(name)?),
        Expr::Paren { expr, .. } => value(expr),
        Expr::Unary { op, expr, .. } => match op {
            UnaryOp::Negate => value(expr)?.checked_neg(),
            UnaryOp::Plus => value(expr),
            _ => None,
        },
        Expr::Binary { op, lhs, rhs, .. } => {
            let (l, r) = (value(lhs)?, value(rhs)?);
            match op {
                BinaryOp::Add => l.checked_add(r),
                BinaryOp::Sub => l.checked_sub(r),
                BinaryOp::Mul => l.checked_mul(r),
                BinaryOp::Div => l.checked_div(r),
                BinaryOp::Mod => l.checked_rem(r),
                BinaryOp::ShiftLeft => l.checked_shl(u32::try_from(r).ok()?),
                BinaryOp::ShiftRight => l.checked_shr(u32::try_from(r).ok()?),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The size of the integer slot `base(bits: width)`; `None` for a base that
/// is not an integer.
pub(crate) fn slot_bits(
    base: ScalarBase,
    width: Option<&Expr>,
    defines: &BTreeMap<String, Expr>,
) -> Option<SlotBits> {
    let default = match base {
        ScalarBase::Bit => 1,
        ScalarBase::Nibble => 4,
        ScalarBase::Byte => 8,
        ScalarBase::Int | ScalarBase::Uint => 32,
        ScalarBase::Longint | ScalarBase::Longuint | ScalarBase::Time => 64,
        _ => return None,
    };
    Some(match width {
        None => SlotBits::Bits(default),
        Some(Expr::Ident { name, .. }) if name == "*" => SlotBits::Unbounded,
        Some(width) => constant_int(width, defines, 0)
            .and_then(|bits| usize::try_from(bits).ok())
            .filter(|bits| *bits > 0)
            .map_or(SlotBits::NotConstant, SlotBits::Bits),
    })
}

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
    /// (`MVL_0`, `MVL_L`, `MVL_1`, `MVL_H`) and the value fits 127 bits.
    pub fn integer_value(&self) -> IntegerRead {
        let mut value: i128 = 0;
        let mut too_wide = false;
        for (index, bit) in self.bits.iter().enumerate() {
            let Some(level) = bit.level() else {
                return IntegerRead::Unknown(index);
            };
            if value >> 126 != 0 && value != 0 {
                too_wide = true;
            }
            value = (value << 1) | i128::from(level);
        }
        if too_wide {
            IntegerRead::TooWide
        } else {
            IntegerRead::Value(value)
        }
    }

    /// Bit `index` (0 is the least significant), or `None` when outside.
    pub fn bit(&self, index: usize) -> Option<MvlVector> {
        self.slice(index, index)
    }

    /// Bits `high` down to `low` (0 is the least significant), or `None`
    /// when `high < low` or `high` is outside the vector.
    pub fn slice(&self, high: usize, low: usize) -> Option<MvlVector> {
        if high < low || high >= self.bits.len() {
            return None;
        }
        let width = self.bits.len();
        Some(MvlVector {
            bits: self.bits[width - 1 - high..width - low].to_vec(),
        })
    }

    /// Bitwise complement through the nine-state table.
    pub fn complement(&self) -> MvlVector {
        MvlVector {
            bits: self.bits.iter().map(|bit| mvl_not(*bit)).collect(),
        }
    }

    /// A bitwise operation through the nine-state tables, or `None` when
    /// the widths differ.
    pub fn bitwise(&self, other: &MvlVector, op: BitwiseOp) -> Option<MvlVector> {
        if self.bits.len() != other.bits.len() {
            return None;
        }
        let bits = self
            .bits
            .iter()
            .zip(&other.bits)
            .map(|(a, b)| match op {
                BitwiseOp::And => mvl_and(*a, *b),
                BitwiseOp::Or => mvl_or(*a, *b),
                BitwiseOp::Xor => mvl_xor(*a, *b),
            })
            .collect();
        Some(MvlVector { bits })
    }

    /// Shift towards the most significant end, filling with `MVL_0`.
    pub fn shift_left(&self, count: usize) -> MvlVector {
        let width = self.bits.len();
        let count = count.min(width);
        let mut bits = self.bits[count..].to_vec();
        bits.extend(std::iter::repeat_n(Mvl::Zero, count));
        MvlVector { bits }
    }

    /// Shift towards the least significant end, filling with `MVL_0`.
    pub fn shift_right(&self, count: usize) -> MvlVector {
        let width = self.bits.len();
        let count = count.min(width);
        let mut bits = vec![Mvl::Zero; count];
        bits.extend_from_slice(&self.bits[..width - count]);
        MvlVector { bits }
    }

    /// The parts joined with the first as the most significant, or `None`
    /// when the result would exceed [`MAX_WIDTH`].
    pub fn concat(parts: &[MvlVector]) -> Option<MvlVector> {
        let total: usize = parts.iter().map(MvlVector::width).sum();
        if total == 0 || total > MAX_WIDTH {
            return None;
        }
        let mut bits = Vec::with_capacity(total);
        for part in parts {
            bits.extend_from_slice(&part.bits);
        }
        Some(MvlVector { bits })
    }

    /// The number of bits needed to hold the value when every bit above
    /// that count is a known zero, i.e. the width of the vector without its
    /// leading known zeros (at least 1).
    pub fn significant_width(&self) -> usize {
        let leading = self
            .bits
            .iter()
            .take_while(|bit| matches!(bit, Mvl::Zero | Mvl::L))
            .count();
        (self.bits.len() - leading).max(1)
    }

    /// The `<width>'b<bits>` spelling, which parses back to the same value.
    pub fn render(&self) -> String {
        let digits: String = self.bits.iter().map(|bit| mvl_letter(*bit)).collect();
        format!("{}'b{digits}", self.bits.len())
    }
}

/// Result of reading a vector as an unsigned integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegerRead {
    /// Every bit is a known level and the value fits 127 bits.
    Value(i128),
    /// The bit at this index (from the most significant end) is unknown.
    Unknown(usize),
    /// Known bits, but more than 127 significant ones.
    TooWide,
}

/// A two-operand bitwise operation on vectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitwiseOp {
    And,
    Or,
    Xor,
}

/// Reduced input of the nine-state tables.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reduced {
    Zero,
    One,
    Uninit,
    Unknown,
}

fn reduce(state: Mvl) -> Reduced {
    match state {
        Mvl::Zero | Mvl::L => Reduced::Zero,
        Mvl::One | Mvl::H => Reduced::One,
        Mvl::U => Reduced::Uninit,
        Mvl::X | Mvl::Z | Mvl::W | Mvl::N => Reduced::Unknown,
    }
}

fn from_reduced(state: Reduced) -> Mvl {
    match state {
        Reduced::Zero => Mvl::Zero,
        Reduced::One => Mvl::One,
        Reduced::Uninit => Mvl::U,
        Reduced::Unknown => Mvl::X,
    }
}

fn mvl_not(a: Mvl) -> Mvl {
    from_reduced(match reduce(a) {
        Reduced::Zero => Reduced::One,
        Reduced::One => Reduced::Zero,
        Reduced::Uninit => Reduced::Uninit,
        Reduced::Unknown => Reduced::Unknown,
    })
}

fn mvl_and(a: Mvl, b: Mvl) -> Mvl {
    from_reduced(match (reduce(a), reduce(b)) {
        (Reduced::Zero, _) | (_, Reduced::Zero) => Reduced::Zero,
        (Reduced::Uninit, _) | (_, Reduced::Uninit) => Reduced::Uninit,
        (Reduced::One, Reduced::One) => Reduced::One,
        _ => Reduced::Unknown,
    })
}

fn mvl_or(a: Mvl, b: Mvl) -> Mvl {
    from_reduced(match (reduce(a), reduce(b)) {
        (Reduced::One, _) | (_, Reduced::One) => Reduced::One,
        (Reduced::Uninit, _) | (_, Reduced::Uninit) => Reduced::Uninit,
        (Reduced::Zero, Reduced::Zero) => Reduced::Zero,
        _ => Reduced::Unknown,
    })
}

fn mvl_xor(a: Mvl, b: Mvl) -> Mvl {
    from_reduced(match (reduce(a), reduce(b)) {
        (Reduced::Uninit, _) | (_, Reduced::Uninit) => Reduced::Uninit,
        (Reduced::Unknown, _) | (_, Reduced::Unknown) => Reduced::Unknown,
        (x, y) if x == y => Reduced::Zero,
        _ => Reduced::One,
    })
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
    parse_based_inner(text, false)
}

/// Parse a based literal as a vector of its declared width even when it
/// has no logic letter (`8'hFF` is `8'b11111111`); used where a width is
/// needed, such as concatenation. Decimal literals are widened too.
pub fn parse_based_vector(text: &str) -> Result<MvlVector, NumeralError> {
    match parse_based_inner(text, true)? {
        Based::Mvl(vector) => Ok(vector),
        Based::Int(_) => unreachable!("a forced vector is always an MVL vector"),
    }
}

fn parse_based_inner(text: &str, force_vector: bool) -> Result<Based, NumeralError> {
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
        'd' => return parse_decimal(&digits, size, force_vector),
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
    if !has_logic && !force_vector && significant <= 127 {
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

fn parse_decimal(
    digits: &[char],
    size: Option<usize>,
    force_vector: bool,
) -> Result<Based, NumeralError> {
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
    let width = fit_width(significant, size)?;
    if significant > 127 {
        return Err(NumeralError::DecimalOverflow);
    }
    if force_vector {
        let bits = (0..width)
            .rev()
            .map(|shift| {
                if shift < 128 && (value >> shift) & 1 == 1 {
                    Mvl::One
                } else {
                    Mvl::Zero
                }
            })
            .collect();
        return Ok(Based::Mvl(MvlVector { bits }));
    }
    Ok(Based::Int(value))
}
