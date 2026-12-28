-- An MVL vector stored into a uint(bits: N) slot must fit its size.
extend sys {
    run() is also {
        var fits: uint(bits: 4) = 8'b00000h01;
        out(fits, "\n");
        var too_wide: uint(bits: 4) = 8'b000h0001;
        out(too_wide, "\n");
    };
};
