-- An `in` port is read by e code and driven from the HDL side, so a
-- write through it reports E0428 (LANG-22); reading it is allowed.
unit mon_u {
    p: in simple_port of uint is instance;
    q: out simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        m.q$ = 1;
        out(m.p$, "\n");
        m.p$ = 2;
        out("not reached\n");
    };
};
