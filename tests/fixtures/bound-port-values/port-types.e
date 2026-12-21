-- Positive LANG-22 rules: values convert to the accessed port's element
-- type on write and read (integer widths wrap with their signedness,
-- bool is non-zero), bound ports of equal element types share the
-- value, an `out` port may be bound to `in` and `inout` ports, and an
-- `in` port may be read. A never-written bool port reads FALSE.
unit src_u {
    n: out simple_port of uint(bits: 4) is instance;
    s: out simple_port of byte is instance;
    b: out simple_port of bool is instance;
    w: out simple_port of bit is instance;
};
unit sink_u {
    n: in simple_port of uint(bits: 4) is instance;
    s: inout simple_port of byte is instance;
    b: in simple_port of bool is instance;
    w: in simple_port of bit is instance;
};
extend sys {
    c: src_u is instance;
    d: sink_u is instance;
    connect_ports() is also { do_bind_unit(c, d); };
    run() is also {
        out(d.b$, "\n");
        c.n$ = 17;
        c.s$ = 200;
        c.b$ = 5;
        c.w$ = 3;
        out(c.n$, " ", d.n$, "\n");
        out(c.s$, " ", d.s$, "\n");
        out(c.b$, " ", d.b$, " ", d.w$, "\n");
    };
};
