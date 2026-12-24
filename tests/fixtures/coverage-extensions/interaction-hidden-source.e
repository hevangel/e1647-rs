-- Hiding a cross source through an override keeps its sampling storage:
-- the cross still records combinations while the report drops the item.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool = n > 0;
        cross n, flag;
    };
    cover cg is also {
        item n using also no_collect;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 0 to 1 { n = i; emit cg; }; };
};
