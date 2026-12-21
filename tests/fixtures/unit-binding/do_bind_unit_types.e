-- do_bind_unit() binds same-named ports of equal element type: a
-- mismatch reports E0429 at the call and binds nothing (LANG-22).
unit wide_u {
    p: out simple_port of uint is instance;
};
unit narrow_u {
    p: in simple_port of uint(bits: 8) is instance;
};
extend sys {
    a: wide_u is instance;
    b: narrow_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also { out("after\n"); };
};
