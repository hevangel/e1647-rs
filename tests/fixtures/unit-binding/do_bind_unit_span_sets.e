-- LANG-28: do_bind_unit() checks the whole bound set. Each pair of
-- ports below is legal (out/in), but with the keep bind in `back_u`
-- the set holds two `out` ports (x.p and y.q): E0428 at the call.
unit front_u {
    p: out simple_port of int is instance;
    q: in simple_port of int is instance;
};
unit back_u {
    p: in simple_port of int is instance;
    q: out simple_port of int is instance;
    keep bind(p, q);
};
extend sys {
    x: front_u is instance;
    y: back_u is instance;
    connect_ports() is also { do_bind_unit(x, y); };
    run() is also { out("after\n"); };
};
