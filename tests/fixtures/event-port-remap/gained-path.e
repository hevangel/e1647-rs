-- LANG-23: an event port with no hdl_path() gains one through
-- remap_hdl_path() in connect_ports() (9.13) and samples it: top.new
-- has three change edges.
unit mon_u {
    p: in event_port is instance;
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
