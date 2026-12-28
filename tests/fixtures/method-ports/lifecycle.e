-- Method-port lifecycle: one in port serves several out ports,
-- disconnect() removes the connection (so the same out port can then
-- be connected to another in port), and a connected pair is a bound set
-- of two. connect() repeated with the same target is a no-op.
method_type get_t(): int;

unit store {
    id: int;
    val: in method_port of get_t is instance;
    val$(): int is { result = id; };
};
unit reader {
    rd: out method_port of get_t is instance;
};
extend sys {
    a: store is instance;
    b: store is instance;
    r1: reader is instance;
    r2: reader is instance;
    keep a.id == 10;
    keep b.id == 20;
    connect_ports() is also {
        r1.rd.connect(a.val);
        r1.rd.connect(a.val);
        r2.rd.connect(a.val);
    };
    run() is also {
        out(r1.rd$(), " ", r2.rd$(), " ", a.val.get_bound_set().size(), "\n");
        r1.rd.disconnect();
        out(r1.rd.is_connected(), " ", a.val.get_bound_set().size(), " ", b.val.is_connected(), "\n");
    };
};
