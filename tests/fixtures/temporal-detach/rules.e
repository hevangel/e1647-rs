extend sys {
    a: event;
    b: event;
    c: event;
    d: event;
    // `b` fires with `a`, `c` one cycle later. The detached operand may
    // start with the lhs match; the attached one must start after it.
    expect @a => detach({@b; @c}) else out("detached rule failed\n");
    expect @a => {@b; @c} else out("attached rule failed\n");
    // `d` fires one cycle before `a`: a detached operand cannot start
    // before the attempt it belongs to, so this obligation stays open.
    expect @a => detach({@d; [..]*cycle; @c}) else out("early operand rule failed\n");
    run() is also {
        emit d;
        wait [1]*cycle;
        emit a;
        emit b;
        wait [1]*cycle;
        emit c;
        wait [1]*cycle;
        out("done\n");
    };
};
