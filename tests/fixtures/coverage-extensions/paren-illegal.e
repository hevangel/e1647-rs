-- An illegal override reports through the normal immediate DUT path,
-- and `prev` keeps the base filter in force.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..3], "", 1); }, illegal = n == 3;
    };
    cover cg is also {
        item n using also (illegal = prev or n == 2);
    };
    setup() is also { set_config(cover, mode, normal, check_illegal_immediately, TRUE); };
    run() is also { for i from 0 to 3 { n = i; emit cg; }; out("after\n"); };
};
