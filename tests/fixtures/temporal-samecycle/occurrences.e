extend sys {
    flag: bool;
    a: event;
    b: event;
    c: event;
    d: event;
    // `a` fires twice in cycle 1 and `b` once, before them; `c` fires in
    // cycle 2. Cycle 1 has two sampling points.
    expect eventually [2]*@a else out("two a in a row failed\n");
    // Only two occurrences exist, so three do not match.
    expect eventually [3]*@a else out("three a failed (expected)\n");
    // The cycle close holds every event of the cycle and its samples.
    expect eventually (@a and @b) else out("a and b failed\n");
    expect eventually (@b and true(flag)) else out("b and flag failed\n");
    // The other points of the cycle do not satisfy the negation.
    expect not (@a and not true(flag)) else out("flag seen false\n");
    // `cycle` spans one whole cycle: `c` is one cycle after `a`, so it is
    // not one further cycle plus an occurrence later.
    expect eventually {@a; cycle; @c} else out("a cycle c failed (expected)\n");
    expect eventually {@a; @c} else out("a then c failed\n");
    // The invariant sees the double occurrence.
    expect not [2]*@a else out("double a seen (expected)\n");
    // Each occurrence opens its own obligation.
    expect @a => @c else out("yield c failed\n");
    expect @a => @d else out("yield d failed (expected)\n");
    run() is also {
        wait [1]*cycle;
        flag = TRUE;
        emit b;
        emit a;
        emit a;
        wait [1]*cycle;
        flag = FALSE;
        emit c;
        wait [1]*cycle;
        out("done\n");
    };
};
