//! CRC arithmetic and byte-window decoding for clause 27.6.

/// Register settings use MSB-first notation. The final XOR is applied
/// before reflecting the output word.
#[derive(Clone, Copy)]
pub(crate) struct Profile {
    pub width: u32,
    pub polynomial: u32,
    pub initial: u32,
    pub final_xor: u32,
    pub reflect_input: bool,
    pub reflect_output: bool,
    pub signed: bool,
}

pub(crate) const CRC8: Profile = Profile {
    width: 8,
    polynomial: 0x07,
    initial: 0,
    final_xor: 0,
    reflect_input: false,
    reflect_output: false,
    signed: false,
};

#[derive(Clone, Copy)]
pub(crate) enum Encoding {
    Bits,
    Bytes,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WindowError {
    OutOfRange { byte_len: usize },
    InvalidItem,
}

/// A window addresses complete bytes in either encoding. Bit lists supply
/// each byte's most-significant bit first, before any profile reflection.
pub(crate) fn checksum_window<T>(
    items: &[T],
    encoding: Encoding,
    offset: i128,
    count: i128,
    read: impl Fn(&T) -> Option<u8>,
    profile: Profile,
) -> Result<i128, WindowError> {
    let (items_per_byte, max_item) = match encoding {
        Encoding::Bits => (8, 1),
        Encoding::Bytes => (1, u8::MAX),
    };
    let byte_len = items.len() / items_per_byte;
    let end = offset
        .checked_add(count)
        .filter(|&end| offset >= 0 && count >= 0 && end <= byte_len as i128)
        .ok_or(WindowError::OutOfRange { byte_len })?;
    let start = offset as usize * items_per_byte;
    let end = end as usize * items_per_byte;

    let sign_bit = 1 << (profile.width - 1);
    let mask = u32::MAX >> (32 - profile.width);
    let mut register = profile.initial;
    for group in items[start..end].chunks_exact(items_per_byte) {
        let mut byte = 0u8;
        for item in group {
            let part = read(item)
                .filter(|&value| value <= max_item)
                .ok_or(WindowError::InvalidItem)?;
            byte = (byte << 1) | part;
        }
        if profile.reflect_input {
            byte = byte.reverse_bits();
        }
        register ^= u32::from(byte) << (profile.width - 8);
        for _ in 0..8 {
            let tap = if register & sign_bit == 0 {
                0
            } else {
                profile.polynomial
            };
            register = ((register << 1) & mask) ^ tap;
        }
    }
    let mut word = register ^ profile.final_xor;
    if profile.reflect_output {
        word = word.reverse_bits() >> (32 - profile.width);
    }
    if profile.signed && word & sign_bit != 0 {
        Ok(i128::from(word) - (1i128 << profile.width))
    } else {
        Ok(i128::from(word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Published CRC RevEng catalogue check values for ASCII 123456789.
    // https://reveng.sourceforge.io/crc-catalogue/17plus.htm
    const BZIP2: Profile = Profile {
        width: 32,
        polynomial: 0x04c1_1db7,
        initial: u32::MAX,
        final_xor: u32::MAX,
        reflect_input: false,
        reflect_output: false,
        signed: false,
    };
    const ISO_HDLC: Profile = Profile {
        reflect_input: true,
        reflect_output: true,
        ..BZIP2
    };

    fn read_byte(item: &u8) -> Option<u8> {
        Some(*item)
    }

    #[test]
    fn published_crc32_vectors_converge_for_byte_and_bit_windows() {
        let message = b"_123456789!";
        let bits: Vec<u8> = message
            .iter()
            .flat_map(|&byte| (0..8).rev().map(move |bit| (byte >> bit) & 1))
            .collect();
        for (profile, expected) in [(BZIP2, 0xfc89_1918), (ISO_HDLC, 0xcbf4_3926)] {
            let byte_result = checksum_window(message, Encoding::Bytes, 1, 9, read_byte, profile);
            let bit_result = checksum_window(&bits, Encoding::Bits, 1, 9, read_byte, profile);
            assert_eq!(byte_result, Ok(expected));
            assert_eq!(bit_result, byte_result);
        }
    }

    #[test]
    fn signed_crc32_uses_the_final_word_after_reflection() {
        let signed = Profile {
            signed: true,
            ..ISO_HDLC
        };
        assert_eq!(
            checksum_window(b"123456789", Encoding::Bytes, 0, 9, read_byte, signed),
            Ok(i128::from(0xcbf4_3926u32 as i32))
        );
        assert_eq!(
            checksum_window(b"\x96\x2d", Encoding::Bytes, 0, 2, read_byte, signed),
            Ok(0x231d_6316)
        );
    }

    #[test]
    fn crc_window_counts_only_complete_bytes_and_checks_overflow() {
        let bits = [1, 0, 0, 1, 0, 1, 1, 0, 1];
        assert_eq!(
            checksum_window(&bits, Encoding::Bits, 0, 1, read_byte, BZIP2),
            checksum_window(&[0x96], Encoding::Bytes, 0, 1, read_byte, BZIP2)
        );
        assert_eq!(
            checksum_window(&bits, Encoding::Bits, 1, 1, read_byte, BZIP2),
            Err(WindowError::OutOfRange { byte_len: 1 })
        );
        assert_eq!(
            checksum_window(&bits, Encoding::Bits, 1, 0, read_byte, BZIP2),
            Ok(0)
        );
        assert_eq!(
            checksum_window(&bits, Encoding::Bits, i128::MAX, 1, read_byte, BZIP2),
            Err(WindowError::OutOfRange { byte_len: 1 })
        );
        assert_eq!(
            checksum_window(&[2; 8], Encoding::Bits, 0, 1, read_byte, BZIP2),
            Err(WindowError::InvalidItem)
        );
    }
}
