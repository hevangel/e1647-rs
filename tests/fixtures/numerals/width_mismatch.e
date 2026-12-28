-- Bitwise operands of different widths are rejected.
extend sys {
    run() is also {
        out(8'b10x1 & 4'b1010, "\n");
    };
};
