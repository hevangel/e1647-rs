-- LANG-23: remap_hdl_path() in connect_ports() (9.13) replaces the
-- path of the port's keep hdl_path() constraint, so the event port
-- samples top.new (one edge) and ignores top.old (three edges).
unit mon_u {
    p: in event_port is instance;
    keep p.hdl_path() == "top.old";
    !hits: uint;
    on p$ { hits += 1; };
    connect_ports() is also { p.remap_hdl_path("top.new"); };
};
extend sys {
    m: mon_u is instance;
    run() is also {
        wait [5] * cycle;
        out(m.hits, "\n");
    };
};
