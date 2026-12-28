unit clk_u {
    event c1;
    event c2;
    !x: uint = 0;
    !y: uint = 0;
    !both: uint = 0;
    !either: uint = 0;
    w_both() @sys.any is { wait rise(x) @c1 and rise(y) @c2; both = both + 1; };
    w_either() @sys.any is { wait rise(x) @c1 or rise(y) @c2; either = either + 1; };
};
extend sys {
    a: clk_u is instance;
    b: clk_u is instance;
    run() is also {
        start a.w_both(); start b.w_both();
        start a.w_either(); start b.w_either();
        sync;
        emit a.c1; emit a.c2; emit b.c1; emit b.c2;
        sync;
        a.x = 1;
        emit b.c1;
        sync;
        out("a both ", a.both, " either ", a.either, "; b both ", b.both, " either ", b.either);
        a.y = 1;
        emit b.c2;
        sync;
        out("a both ", a.both, " either ", a.either, "; b both ", b.both, " either ", b.either);
        emit a.c1; emit a.c2;
        sync;
        out("a both ", a.both, " either ", a.either, "; b both ", b.both, " either ", b.either);
        b.x = 1; b.y = 1;
        emit b.c1; emit b.c2;
        sync;
        out("a both ", a.both, " either ", a.either, "; b both ", b.both, " either ", b.either);
    };
};
