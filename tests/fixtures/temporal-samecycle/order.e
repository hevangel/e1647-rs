extend sys {
    flag: bool;
    a: event;
    b: event;
    x: event;
    y: event;
    u: event;
    v: event;
    clk: event;
    // Cycle 1 emits `y`, `x`, `x`: `y` comes before both `x`.
    expect eventually {@x; @y} else out("y x x: x then y failed (expected)\n");
    expect eventually {@y; @x} else out("y x x: y then x failed\n");
    // Cycle 1 emits `a`, `a`, `b`: `b` comes after both `a`.
    expect eventually {@a; @b} else out("a a b: a then b failed\n");
    expect eventually {@b; @a} else out("a a b: b then a failed (expected)\n");
    // Events of one cycle stay simultaneous for `and`, and read the
    // cycle's samples, however a repeat splits the cycle.
    expect eventually (@x and @y) else out("x and y failed\n");
    expect eventually (@y and true(flag)) else out("y and flag failed\n");
    // One occurrence each shares a point, in either order: no sequence.
    expect eventually {@u; @v} else out("u v once: u then v failed (expected)\n");
    // Each sampling event reads the cycle's proposition once.
    expect eventually (true(flag) @clk) else out("flag on clk failed\n");
    expect eventually {true(flag) @clk; true(flag) @clk} else out("flag twice failed (expected)\n");
    run() is also {
        flag = TRUE;
        wait [1]*cycle;
        emit y;
        emit x;
        emit x;
        emit a;
        emit a;
        emit b;
        emit u;
        emit v;
        emit clk;
        emit clk;
        wait [1]*cycle;
        out("done\n");
    };
};
