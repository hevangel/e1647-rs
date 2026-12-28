-- A `keep bind` between event ports of different instances is not a
-- modelled binding (only the unit's own ports, `empty`, and the
-- procedural do_bind_unit() edges are): it reports E0424 at run start
-- rather than silently leaving the ports unconnected.
unit leaf_u {
    ev: in event_port is instance;
};
extend sys {
    a: leaf_u is instance;
    b: leaf_u is instance;
    keep bind(a.ev, b.ev);
    run() is also { emit a.ev$; out("ran\n"); };
};
