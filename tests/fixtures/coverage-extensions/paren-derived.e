-- Crosses and transitions are extended by kind and sources, or by their
-- effective name through `item <name> using also`.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..3], "", 1); };
        item flag: bool;
        cross n, flag;
        transition n;
    };
    cover cg is also {
        cross n, flag using also (ignore = flag, at_least = 1);
        transition n using also (illegal = FALSE, ignore = prev_n == n);
        item transition__n using also (at_least = 2);
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        for i from 0 to 3 { n = i % 2; flag = i == 3; emit cg; };
    };
};
