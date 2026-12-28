-- do_bind_unit() rejects two `out` ports of the same name: both would
-- drive the bound set (LANG-22, E0428).
unit drv_u {
    p: out simple_port of uint is instance;
};
extend sys {
    a: drv_u is instance;
    b: drv_u is instance;
    connect_ports() is also { do_bind_unit(a, b); };
    run() is also { out("after\n"); };
};
