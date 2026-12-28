extend sys {
    a: event;
    b: event;
    c: event;
    !phase: uint = 0;
    driver() @sys.any is {
        emit a;
        emit b;
        sync;
        phase = 1;
        emit c;
        sync;
        phase = 2;
        emit a;
        sync;
        phase = 3;
        emit b;
        sync;
        phase = 4;
        emit c;
    };
    run() is also {
        start driver();
        // Matches when `c` first fires: `b` fired together with `a`.
        wait {@a; detach({@b; @c})};
        out("detached wait matched in phase ", phase, "\n");
        // Without detach the operand starts after `a`, so only the
        // later a, b, c run matches.
        wait {@a; {@b; @c}};
        out("attached wait matched in phase ", phase, "\n");
    };
};
