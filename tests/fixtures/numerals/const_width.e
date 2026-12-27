-- A constant `bits:` expression sizes the slot.
define W 2;
extend sys {
    run() is also {
        var fits: uint(bits: W * 2) = 8'b0000h001;
        out(fits, "\n");
        var v := 8'b000h0001;
        var over: uint(bits: W * 2) = v;
        out("not reached\n");
    };
};
