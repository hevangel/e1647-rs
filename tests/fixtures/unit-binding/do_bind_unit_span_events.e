-- LANG-28: the same whole-set check for event ports: two `out` event
-- ports reached through keep bind and do_bind_unit report E0428.
unit front_u {
    p: out event_port is instance;
    q: in event_port is instance;
};
unit back_u {
    p: in event_port is instance;
    q: out event_port is instance;
    keep bind(p, q);
};
extend sys {
    x: front_u is instance;
    y: back_u is instance;
    connect_ports() is also { do_bind_unit(x, y); };
    run() is also { out("after\n"); };
};
