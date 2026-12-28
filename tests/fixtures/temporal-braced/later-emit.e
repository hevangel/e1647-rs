<'
extend sys {
    event d;
    // The occurrence of `d` before the wait does not complete `cycle`; the
    // one emitted later in the same cycle does.
    waiter() @sys.any is {
        wait {cycle} @d;
        out("resumed after step ", sys.n, "\n");
    };
    !n: uint;
    run() is also {
        emit d;
        start waiter();
        for i from 0 to 4 {
            sys.n = i;
            out("step ", i, "\n");
            if i == 2 then { emit d; };
            wait cycle;
        };
    };
};
'>
