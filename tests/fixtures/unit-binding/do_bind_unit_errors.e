-- do_bind_unit() errors: a port of the first unit with no same-named
-- port in the second (the call is directed), a simple/event kind
-- mismatch, a port declared keep bind(p, empty), a unit bound to
-- itself, a struct argument, and a call outside connect_ports()
-- (E0420). A failing call binds nothing.
unit two_u {
    p: inout simple_port of bit is instance;
    extra: in simple_port of bit is instance;
};
unit one_u {
    p: inout simple_port of bit is instance;
};
unit event_u {
    p: in event_port is instance;
};
unit empty_u {
    p: inout simple_port of bit is instance;
    keep bind(p, empty);
};
struct plain_s {
    n: int;
};
unit missing_case_u {
    x: two_u is instance;
    y: one_u is instance;
    connect_ports() is also { do_bind_unit(x, y); };
};
unit kind_case_u {
    x: one_u is instance;
    y: event_u is instance;
    connect_ports() is also { do_bind_unit(x, y); };
};
unit empty_case_u {
    x: one_u is instance;
    y: empty_u is instance;
    connect_ports() is also { do_bind_unit(x, y); };
};
unit self_case_u {
    x: one_u is instance;
    connect_ports() is also { do_bind_unit(x, x); };
};
unit struct_case_u {
    x: one_u is instance;
    !s: plain_s;
    connect_ports() is also { s = new; do_bind_unit(x, s); };
};
extend sys {
    m: missing_case_u is instance;
    k: kind_case_u is instance;
    e: empty_case_u is instance;
    c: self_case_u is instance;
    t: struct_case_u is instance;
    run() is also {
        out(m.y.p.is_connected(), " ", e.x.p.is_connected(), "\n");
        do_bind_unit(m.y, k.x);
    };
};
