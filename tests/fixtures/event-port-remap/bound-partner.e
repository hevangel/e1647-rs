-- LANG-23 with LANG-20: `b.p` has no hdl_path() and is bound to
-- `a.p`, whose keep hdl_path() names top.old but is remapped to
-- top.new. Both ports occur once per top.new edge (one), and the
-- three top.old edges are not sampled.
unit drv_u {
    p: in event_port is instance;
    keep p.hdl_path() == "top.old";
    !hits: uint;
    on p$ { hits += 1; };
    connect_ports() is also { p.remap_hdl_path("top.new"); };
};
unit mon_u {
    p: in event_port is instance;
    !hits: uint;
    on p$ { hits += 1; };
};
extend sys {
    a: drv_u is instance;
    b: mon_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also {
        wait [5] * cycle;
        out(a.hits, " ", b.hits, "\n");
    };
};
