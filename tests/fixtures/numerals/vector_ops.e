-- Bitwise operators, shifts, slices, indexing and concatenation on MVL
-- vectors (bit 0 is the least significant bit).
extend sys {
    run() is also {
        var v: uint = 0;
        out(8'b10x1_0z01 & 8'b1111_0000, "\n");
        out(8'b10x1_0z01 | 8'b0000_1111, "\n");
        out(8'b10x1_0z01 ^ 8'b1111_1111, "\n");
        out(~8'b10x1_0z01, "\n");
        out(8'b10x1_0z01 << 3, "\n");
        out(8'b10x1_0z01 >> 3, "\n");
        out(8'b10x1_0z01[7:4], " ", 8'b10x1_0z01[5], "\n");
        out(%{4'bx1, 4'hF, 2'bz0, true}, "\n");
        out(%{8'hAA, 8'b0x} == %{8'hAA, 8'b0x}, "\n");
        var wide := %{200'bx, 200'b1};
        out(wide[399:396], " ", wide[3:0], "\n");
        out((wide << 200)[399:396], "\n");
    };
};
