-- MVL spellings in expressions: digits expand per base, short digits pad
-- with zero, unsized literals are 32 bits wide.
extend sys {
    run() is also {
        out(4'b0x1z, " ", 6'oZ7, " ", 'hxZ, "\n");
        out(4'b1_0, " ", 'b1z, "\n");
        var inferred := 4'bx;
        out(inferred, " ", inferred == 4'bx, "\n");
    };
};
