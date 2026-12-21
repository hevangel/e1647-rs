-- A bound set may hold at most one `out` port: two would both drive
-- the shared value (LANG-22, E0428 on access).
unit mon_u {
    p: out simple_port of uint is instance;
    q: out simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        out("before\n");
        out(m.p$, "\n");
    };
};
