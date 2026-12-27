unit n_u {
    event a;
    event clk;
    expect eventually (@a @clk) else out("instance never sampled a (expected once)\n");
};
extend sys {
    flag: bool;
    a: event;
    b: event;
    clk: event;
    c2: event;
    never: event;
    u1: n_u is instance;
    u2: n_u is instance;
    w_clocked() @sys.any is {
        wait @a @clk;
        out("clocked wait done\n");
    };
    // An event atom waits for its sampling event.
    expect eventually (@a @never) else out("a on never failed (expected)\n");
    expect eventually (true(flag) @never) else out("flag on never failed (expected)\n");
    // `a` occurs in an earlier cycle than `clk` and is sampled by it.
    expect eventually (@a @clk) else out("latched a failed\n");
    // One occurrence is sampled once.
    expect eventually ([2]*@a @clk) else out("two sampled a failed (expected)\n");
    // Consecutive items are consecutive occurrences of the clock, so `a`
    // and `b` of one sampling period do not form a sequence.
    expect eventually {@a @clk; @b @clk} else out("items in one period failed (expected)\n");
    expect eventually ({@a; @b} @clk) else out("braced sequence failed (expected)\n");
    expect eventually (@a @clk and @b @clk) else out("a and b on clk failed\n");
    // `c2` occurs before `a` and never after it.
    expect eventually (@a @c2) else out("a on c2 failed (expected)\n");
    expect not (@a @clk) else out("sampled a seen (expected)\n");
    run() is also {
        start w_clocked();
        flag = TRUE;
        wait [1]*cycle;
        emit c2;
        wait [1]*cycle;
        emit a;
        emit b;
        emit u1.a;
        emit u2.a;
        wait [2]*cycle;
        out("clk\n");
        emit clk;
        emit u1.clk;
        wait [2]*cycle;
        emit clk;
        wait [2]*cycle;
        out("done\n");
    };
};
