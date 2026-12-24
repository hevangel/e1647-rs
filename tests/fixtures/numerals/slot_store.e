-- MVL vectors stored into integer slots.
extend sys {
    run() is also {
        var known: uint(bits: 8) = 4'bh0l1;
        out(known, "\n");
        var unknown: uint(bits: 8) = 8'b10x1;
        out(unknown, "\n");
    };
};
