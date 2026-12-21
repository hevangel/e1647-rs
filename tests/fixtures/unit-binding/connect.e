-- connect() (9.13) is the directed method-port connection (see
-- tests/fixtures/method-ports/). On a simple or event port it is an
-- E0402 operand error that names the binding forms that do apply; a
-- wrong argument count is the arity error.
extend sys {
    p: inout simple_port of bit is instance;
    q: inout simple_port of bit is instance;
    ev: in event_port is instance;
    connect_ports() is also { ev.connect(ev); };
    check_generation() is also { p.connect(); };
    run() is also { p.connect(q); };
};
