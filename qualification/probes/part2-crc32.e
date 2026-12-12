<'
extend sys {
    run() is also {
        var zeroes: list of byte = {0; 0};
        var ascii_digits: list of byte = {49; 50; 51; 52; 53; 54; 55; 56; 57};
        var frame_bytes: list of byte = {0xe1; 0x96; 0x2d; 0x07};
        var payload_bits: list of bit = {1; 0; 0; 1; 0; 1; 1; 0; 0; 0; 1; 0; 1; 1; 0; 1};
        var reversed_bytes: list of byte = {0x69; 0xb4};

        outf("E1647_RESULT crc32_zero1=%08x\n", zeroes.crc_32(0, 1).as_a(uint));
        outf("E1647_RESULT crc32_zero2=%08x\n", zeroes.crc_32(0, 2).as_a(uint));
        outf("E1647_RESULT crc32_digits=%08x\n", ascii_digits.crc_32(0, 9).as_a(uint));
        outf("E1647_RESULT crc32_window=%08x\n", frame_bytes.crc_32(1, 2).as_a(uint));
        outf("E1647_RESULT crc32_bits=%08x\n", payload_bits.crc_32(0, 2).as_a(uint));
        outf("E1647_RESULT crc32_reversed_bytes=%08x\n", reversed_bytes.crc_32(0, 2).as_a(uint));
        out("E1647_RESULT crc32_digits_is_negative=", ascii_digits.crc_32(0, 9) < 0, "\n");
        out("E1647_RESULT crc32_window_is_negative=", frame_bytes.crc_32(1, 2) < 0, "\n");

        outf("E1647_RESULT flip_zero1=%08x\n", zeroes.crc_32_flip(0, 1).as_a(uint));
        outf("E1647_RESULT flip_zero2=%08x\n", zeroes.crc_32_flip(0, 2).as_a(uint));
        outf("E1647_RESULT flip_digits=%08x\n", ascii_digits.crc_32_flip(0, 9).as_a(uint));
        outf("E1647_RESULT flip_window=%08x\n", frame_bytes.crc_32_flip(1, 2).as_a(uint));
        outf("E1647_RESULT flip_bits=%08x\n", payload_bits.crc_32_flip(0, 2).as_a(uint));
        out("E1647_RESULT flip_digits_is_negative=", ascii_digits.crc_32_flip(0, 9) < 0, "\n");
        out("E1647_RESULT flip_window_is_negative=", frame_bytes.crc_32_flip(1, 2) < 0, "\n");

        outf("E1647_RESULT crc8_digits=%02x\n", ascii_digits.crc_8(0, 9).as_a(uint));
        outf("E1647_RESULT crc8_window=%02x\n", frame_bytes.crc_8(1, 2).as_a(uint));
        outf("E1647_RESULT crc8_bits=%02x\n", payload_bits.crc_8(0, 2).as_a(uint));
        out("E1647_DONE part2-crc32\n");
    };
};
'>
