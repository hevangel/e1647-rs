-- do_bind_unit() rejects two `out` event ports of the same name
-- (LANG-26: the one-driver rule covers event ports, E0428).
unit ev_u {
    ev: out event_port is instance;
};
extend sys {
    a: ev_u is instance;
    b: ev_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also { out("after\n"); };
};
