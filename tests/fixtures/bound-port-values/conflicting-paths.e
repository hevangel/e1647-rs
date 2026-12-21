-- Two different hdl_path() bindings in one bound set leave the set
-- with no single value source: the access reports E0427 and names both
-- members and paths (LANG-20).
unit mon_u {
    p: in simple_port of bit is instance;
    q: in simple_port of bit is instance;
    keep p.hdl_path() == "top.a";
    keep q.hdl_path() == "top.b";
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
    run() is also {
        out("before\n");
        out(m.p$, "\n");
        out("after\n");
    };
};
