-- LANG-29: as_a of a vector applies the width-on-store rule.
extend sys {
    run() is also {
        var v := 8'b0000h001;
        out(v.as_a(uint(bits: 4)), " ", -v, "\n");
        var wide := 8'b000h0001;
        out(wide.as_a(uint(bits: 4)));
    };
};
