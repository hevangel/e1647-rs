type color_t: [RED, GREEN, BLUE, BLACK, WHITE];
extend sys {
    event cg;
    !n: uint = 0;
    !c: color_t = RED;
    cover cg using at_least = 2 is {
        // COV-12: a mixed set literal bound list covers the union of its parts.
        item n: uint using ranges = {
            range([0, 3 .. 5], "", 1);
            range([7, 9 .. 10]);
            range([14, 12 .. 13, 11], "merged", UNDEF, 1);
            range([20, 22 .. 23, 21 .. 22, 30], "named");
        };
        item c: color_t using ranges = {
            range([RED, BLUE .. BLACK]);
            range([GREEN]);
        };
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also {
        for each (v) in {0; 1; 2; 3; 7; 8; 9; 10; 10; 11; 22; 30; 31} {
            n = v;
            emit cg;
        };
        c = BLACK;
        emit cg;
        c = WHITE;
        emit cg;
    };
};
