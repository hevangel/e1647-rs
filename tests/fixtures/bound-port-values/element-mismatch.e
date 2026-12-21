-- Ports of one bound set must have the same element type (LANG-22,
-- E0429 on access); `uint` and `uint(bits: 8)` are different types.
unit mon_u {
    p: in simple_port of uint is instance;
    q: out simple_port of uint(bits: 8) is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        out("before\n");
        out(m.q$, "\n");
    };
};
