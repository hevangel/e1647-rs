extend sys {
    x: event;
    y: event;
    c: event;
    never: event;
    w_seq() @sys.any is {
        wait {@x; @y};
        out("wait sequence done\n");
    };
    w_then() @sys.any is {
        wait {{@x; @y}; @c};
        out("wait nested sequence done\n");
    };
    // `x`, `y` and `c` fire in three consecutive cycles. A sequence on the
    // left of `=>` ends where its last item does, so only one obligation
    // opens, at `y`.
    expect {@x; @y} => @c else out("yield failed\n");
    expect {@x; @y} => @never else out("yield never failed (expected)\n");
    // The right side ends at its last item too.
    expect @x => {@y; @c} else out("yield rhs failed\n");
    expect eventually {@x; @y} else out("eventually failed\n");
    expect eventually {@x; @c} else out("eventually x c failed (expected)\n");
    // A zero-count repeat takes no state.
    expect eventually {@x; ~[0..2]*cycle; @y} else out("empty repeat failed\n");
    expect eventually {@x; [0]*cycle; @c} else out("zero repeat failed (expected)\n");
    expect @x => {[0]*cycle; @y} else out("zero rhs failed\n");
    // The invariant is violated once, when the sequence ends.
    expect not {@x; @y} else out("not sequence seen (expected)\n");
    run() is also {
        start w_seq();
        start w_then();
        wait [1]*cycle;
        emit x;
        out("x\n");
        wait [1]*cycle;
        emit y;
        out("y\n");
        wait [1]*cycle;
        emit c;
        out("c\n");
        wait [2]*cycle;
        out("done\n");
    };
};
