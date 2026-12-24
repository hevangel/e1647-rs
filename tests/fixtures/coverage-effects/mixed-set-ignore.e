extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        // LANG-21: a mixed value/range literal in an ignore predicate.
        item n: int using ranges = { range([0..5], "", 1); }, ignore = n in [0, 2 .. 3];
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 0 to 5 { n = i; emit cg; }; };
};
