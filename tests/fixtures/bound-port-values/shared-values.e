-- Simple ports without an hdl_path() share one value across their
-- bound set (9.13, LANG-20): a write through any member is read
-- through every other, over `keep bind(p, q)` inside a unit and
-- `do_bind_unit()` across instances, transitively. A member that was
-- never written reads 0. After `disconnect()` a port keeps the last
-- value it held, and later writes no longer cross.
unit leaf_u {
    p: out simple_port of uint is instance;
};
unit hub_u {
    p: in simple_port of uint is instance;
    q: inout simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    a: leaf_u is instance;
    b: hub_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also {
        out(a.p$, " ", b.p$, " ", b.q$, "\n");
        a.p$ = 5;
        out(a.p$, " ", b.p$, " ", b.q$, "\n");
        b.q$ = 9;
        out(a.p$, " ", b.p$, " ", b.q$, "\n");
        a.p.disconnect();
        b.q$ = 3;
        out(a.p$, " ", b.p$, " ", b.q$, "\n");
        a.p$ = 4;
        out(a.p$, " ", b.p$, " ", b.q$, "\n");
    };
};
