-- do_bind_unit(a, b) (9.13.5) in connect_ports(): every port of a is
-- bound to b's port of the same name, across instances; b's extra port
-- r stays unbound. The bound sets join the keep bind edges, and
-- disconnect() drops the procedural edges too.
unit leaf_u {
    p: inout simple_port of bit is instance;
    q: in simple_port of bit is instance;
    e: in event_port is instance;
};
unit other_u {
    p: inout simple_port of bit is instance;
    q: in simple_port of bit is instance;
    e: in event_port is instance;
    r: in simple_port of bit is instance;
    s: in simple_port of bit is instance;
    keep bind(q, s);
};
extend sys {
    a: leaf_u is instance;
    b: other_u is instance;
    connect_ports() is also {
        do_bind_unit(a, b);
        do_bind_unit(a, b);
    };
    run() is also {
        out(a.p.get_bound_set().size(), " ", a.p.is_connected(), "\n");
        out(a.q.get_bound_set().size(), " ", b.s.is_connected(), "\n");
        out(a.e.is_connected(), " ", b.r.is_connected(), "\n");
        b.p.disconnect();
        out(a.p.get_bound_set().size(), " ", a.p.is_connected(), "\n");
        a.q.disconnect_bound_set();
        out(b.q.is_connected(), " ", b.s.is_connected(), "\n");
    };
};
