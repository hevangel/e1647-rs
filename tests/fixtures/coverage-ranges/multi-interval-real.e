extend sys {
    event cg;
    !x: real = 0.0;
    cover cg is {
        // COV-13: a real bucket covers the union of its parts. Overlapping
        // or touching parts merge; a width splits each part separately.
        item x: real using ranges = {
            range([0.0, 1.5 .. 2.0]);
            range([3.0 .. 3.5, 3.25 .. 4.0, 6.0], "three_to_four_or_six", UNDEF, 2);
            range([-2.0 .. -1.0, 8.0 .. 9.0], "", 0.5);
            range([5.0 .. 5.5, 5.5 .. 5.75]);
        };
        transition x;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        emit cg;
        x = 1.0; emit cg;
        x = 2.0; emit cg;
        x = 6.0; emit cg;
        x = 3.9; emit cg;
        x = 4.5; emit cg;
        x = -1.0; emit cg;
        x = 8.25; emit cg;
        x = 5.75; emit cg;
    };
};
