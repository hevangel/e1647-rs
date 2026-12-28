extend sys {
    event cg;
    !n: uint = 0;
    cover cg is {
        // COV-12: a multi-interval bucket is excluded only when every part
        // is ignored; crosses and transitions use the bucket identities.
        item n: uint using ranges = {
            range([0, 5], "low_or_five");
            range([1, 6 .. 7], "one_or_six");
            range([2, 8]);
        }, ignore = n in [0, 5, 6 .. 7], per_instance;
        item flag: bool = FALSE;
        cross n, flag;
        transition n;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        for i from 0 to 8 { n = i; emit cg; };
        n = 1;
        emit cg;
    };
};
