-- A renamed cross is extended by its sources or by its new name.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool;
        cross n, flag using name = "pairs";
    };
    cover cg is also {
        cross n, flag using also weight = 5;
        item pairs using also ignore = n == 1 and flag;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        for i from 0 to 3 { n = i / 2; flag = i % 2 == 1; emit cg; };
    };
};
