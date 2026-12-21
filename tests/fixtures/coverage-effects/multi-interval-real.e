extend sys {
    event cg;
    !x: real = 0.0;
    cover cg is {
        // COV-13: a multi-interval real bucket is excluded only when every
        // part is ignored; crosses and transitions use the bucket identities.
        item x: real using ranges = {
            range([0.0, 2.0 .. 3.0], "zero_or_two");
            range([-1.0, 5.0]);
            range([10.0 .. 11.0, 20.0], "gone");
        }, ignore = x >= 10.0 or x == -1.0, per_instance;
        item flag: bool = FALSE;
        cross x, flag;
        transition x;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        emit cg;
        x = 2.5; emit cg;
        x = -1.0; emit cg;
        x = 5.0; emit cg;
        x = 20.0; emit cg;
        x = 0.0; emit cg;
    };
};
