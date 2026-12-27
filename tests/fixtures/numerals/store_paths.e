-- Fields, list elements, parameters and return values apply one rule.
type nib_t: uint(bits: 4);
struct holder_s {
    !f: nib_t;
    !l: list of nib_t;
    low(x: uint(bits: 4)): uint(bits: 4) is {
        return x;
    };
};
extend sys {
    !h: holder_s;
    run() is also {
        h = new;
        var v := 8'b0000h001;
        h.f = v;
        h.l.add0(v);
        h.l.push(v);
        h.l.push0(v);
        h.l.insert(1, v);
        h.l[0] = 4'bh;
        h.l.resize(7, v, TRUE);
        out(h.f, " ", h.l, " ", h.low(v), "\n");
        var wide := 8'b000h0001;
        h.l.insert(0, wide);
        out("not reached\n");
    };
};
