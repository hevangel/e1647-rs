extend sys {
    run() is also {
        var octets: list of byte = {1; 2};
        var payload_bits: list of bit;
        var word: int = octets.crc_32(0, 2);
        var flipped: int = payload_bits.crc_32_flip(0, 0);
        out(octets.crc_32(FALSE, 1));
        out(payload_bits.crc_32_flip(0, "length"));
        out(octets.crc_32(0));
        out(payload_bits.crc_32_flip(0, 1.5));
        var wrong: bool = payload_bits.crc_32_flip(0, 0);
    };
};
