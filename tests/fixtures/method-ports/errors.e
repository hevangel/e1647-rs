-- Method-port connection and call errors. Each failing call sits in its
-- own unit; a failing connect() connects nothing.
method_type one_t(x: int): int;
method_type two_t(x: int): int;

unit target_u {
    t: in method_port of one_t is instance;
    t$(x: int): int is { result = x + 1; };
    u: in method_port of two_t is instance;
    u$(x: int): int is { result = x + 2; };
    sp: inout simple_port of bit is instance;
};
unit empty_u {
    t: in method_port of one_t is instance;
    t$(x: int): int is { result = x; };
    keep bind(t, empty);
};
unit source_u {
    o: out method_port of one_t is instance;
    o2: out method_port of one_t is instance;
    sp: inout simple_port of bit is instance;
};
unit dir_case_u {
    s: source_u is instance;
    connect_ports() is also { s.o.connect(s.o2); };
};
unit reverse_case_u {
    s: source_u is instance;
    d: target_u is instance;
    connect_ports() is also { d.t.connect(s.o); };
};
unit type_case_u {
    s: source_u is instance;
    d: target_u is instance;
    connect_ports() is also { s.o.connect(d.u); };
};
unit kind_case_u {
    s: source_u is instance;
    d: target_u is instance;
    connect_ports() is also { s.o.connect(d.sp); };
};
unit simple_case_u {
    s: source_u is instance;
    d: target_u is instance;
    connect_ports() is also { s.sp.connect(d.t); };
};
unit operand_case_u {
    s: source_u is instance;
    connect_ports() is also { s.o.connect(5); };
};
unit second_case_u {
    s: source_u is instance;
    d: target_u is instance;
    e: target_u is instance;
    connect_ports() is also { s.o.connect(d.t); s.o.connect(e.t); };
};
unit empty_case_u {
    s: source_u is instance;
    d: empty_u is instance;
    connect_ports() is also { s.o.connect(d.t); };
};
unit unbound_call_u {
    s: source_u is instance;
    run() is also { var n: int = s.o$(1); out(n, "\n"); };
};
unit arity_case_u {
    s: source_u is instance;
    d: target_u is instance;
    connect_ports() is also { s.o.connect(d.t); };
    run() is also { var n: int = s.o$(1, 2); out(n, "\n"); };
};
unit phase_case_u {
    s: source_u is instance;
    d: target_u is instance;
    run() is also { s.o.connect(d.t); };
};
extend sys {
    c1: dir_case_u is instance;
    c2: reverse_case_u is instance;
    c3: type_case_u is instance;
    c4: kind_case_u is instance;
    c5: simple_case_u is instance;
    c6: operand_case_u is instance;
    c7: second_case_u is instance;
    c8: empty_case_u is instance;
    c9: unbound_call_u is instance;
    c10: arity_case_u is instance;
    c11: phase_case_u is instance;
    run() is also {
        out(c1.s.o.is_connected(), c7.s.o.is_connected(), "\n");
    };
};
