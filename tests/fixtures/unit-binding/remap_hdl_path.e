-- remap_hdl_path() (9.13) in connect_ports(): a port without an HDL
-- path gains one (and so is connected); the argument must be a
-- non-empty string (E0402) and the call is legal only in
-- connect_ports() (E0420).
unit io_u {
    p: inout simple_port of bit is instance;
    q: inout simple_port of bit is instance;
    connect_ports() is also { p.remap_hdl_path("top.p"); };
};
unit bad_value_u {
    p: inout simple_port of bit is instance;
    connect_ports() is also { p.remap_hdl_path(5); };
};
unit bad_empty_u {
    p: inout simple_port of bit is instance;
    connect_ports() is also { p.remap_hdl_path(""); };
};
extend sys {
    io: io_u is instance;
    v: bad_value_u is instance;
    x: bad_empty_u is instance;
    post_generate() is also { io.q.remap_hdl_path("top.q"); };
    run() is also {
        out(io.p.is_connected(), " ", io.q.is_connected(), "\n");
        io.q.remap_hdl_path("top.q");
    };
};
