-- An MVL vector cannot be written to a simple port: the HDL bridge carries
-- integers only (LANG-01, E0429).
unit mon_u {
    p: out simple_port of uint is instance;
    q: in simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        m.p$ = 3;
        out(m.q$, "\n");
        m.p$ = 4'b1x01;
        out("not reached\n");
    };
};
