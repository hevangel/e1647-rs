-- Instance filters added by an override follow the per_unit_instance
-- scope of the group: each unit instance binds its own `inst`.
unit ext_u {
    event cg;
    !n: int = 0;
    !skip: int = -1;
    cover cg using per_unit_instance is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    cover cg is also {
        item n using also instance_ignore = n == inst.skip;
    };
    send(v: int) is { n = v; emit cg; };
};
extend sys {
    a: ext_u is instance;
    b: ext_u is instance;
    setup() is also { set_config(cover, mode, normal); a.skip = 0; };
    run() is also { a.send(0); a.send(1); b.send(0); };
};
