-- LANG-23: the reverse of simple-remap-resolves-conflict. Both
-- members' keep hdl_path() name top.a, but remap_hdl_path() moves `q`
-- to top.b, so the bound set has two HDL objects and the access
-- reports E0427 with the remapped path.
unit mon_u {
    p: in simple_port of bit is instance;
    q: in simple_port of bit is instance;
    keep p.hdl_path() == "top.a";
    keep q.hdl_path() == "top.a";
    keep bind(p, q);
    connect_ports() is also { q.remap_hdl_path("top.b"); };
};
extend sys {
    m: mon_u is instance;
    run() is also {
        out("before\n");
        out(m.p$, "\n");
        out("after\n");
    };
};
