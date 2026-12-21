-- Method ports (9.13): an out port calls the method that implements
-- the connected in port. The declarations type-check clean.
method_type add_t(a: int, b: int): int;
method_type note_t(msg: string);

unit server {
    srv_add: in method_port of add_t is instance;
    srv_note: in method_port of note_t is instance;
    srv_add$(a: int, b: int): int is {
        result = a + b;
    };
    srv_note$(msg: string) is {
        out("server got: ", msg, "\n");
    };
};

unit client {
    cli_add: out method_port of add_t is instance;
    cli_note: out method_port of note_t is instance;
    run() is also {
        var sum: int = cli_add$(20, 22);
        out("sum = ", sum, "\n");
        cli_note$("hello");
        out("connected: ", cli_add.is_connected(), " ", cli_add.get_bound_set().size(), "\n");
    };
};

extend sys {
    s: server is instance;
    c: client is instance;
    connect_ports() is also {
        c.cli_add.connect(s.srv_add);
        c.cli_note.connect(s.srv_note);
    };
};
