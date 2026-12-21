-- LANG-23: the bound-set path check of LANG-20 uses each member's
-- effective path. `q`'s keep hdl_path() differs from `p`'s, which
-- alone would report E0427, but remap_hdl_path() moves `q` onto
-- top.a, so the set has one HDL object and reads it.
unit mon_u {
    p: in simple_port of bit is instance;
    q: in simple_port of bit is instance;
    keep p.hdl_path() == "top.a";
    keep q.hdl_path() == "top.b";
    keep bind(p, q);
    connect_ports() is also { q.remap_hdl_path("top.a"); };
};
extend sys {
    m: mon_u is instance;
    run() is also {
        out(m.p$, " ", m.q$, "\n");
    };
};
