-- A value written to a simple port must suit its element type: a
-- string cannot be written to an integer port (LANG-22, E0429).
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
        m.p$ = "text";
        out("not reached\n");
    };
};
