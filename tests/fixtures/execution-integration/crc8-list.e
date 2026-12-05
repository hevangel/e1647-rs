type octet_t: byte;
extend sys {
    run() is also {
        var octets: list of octet_t = {0; 49; 50; 51; 52; 53; 54; 55; 56; 57; 0};
        out(octets.crc_8(1, 9), " ", octets.crc_8(1, 1), " ", octets.crc_8(octets.size(), 0), "\n");
        var binary_data: list of bit = {1; 1; 1; 1; 1; 1; 1; 1; 0; 0; 1; 1; 0; 0; 0; 1; 1};
        out(binary_data.crc_8(1, 1), "\n");
    };
};
