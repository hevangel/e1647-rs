<'
// Each instance's TCM counts the occurrences of its own clock: `fast` is
// emitted on even cycles, `slow` on every third cycle.
unit worker_u {
    event clk;
    event a;
    event b;
    !id: string;
    pair() @clk is {
        wait {@a; @b};
        out(id, " a then b\n");
    };
    counts() @clk is {
        out(id, " entry\n");
        wait cycle;
        out(id, " wait cycle\n");
        wait [2]*cycle;
        out(id, " wait [2]\n");
        sync;
        out(id, " sync\n");
        wait [2]*@clk;
        out(id, " wait [2]*@clk\n");
    };
};
extend sys {
    fast: worker_u is instance;
    slow: worker_u is instance;
    run() is also {
        fast.id = "fast";
        slow.id = "slow";
        start fast.counts();
        start slow.counts();
        start fast.pair();
        start slow.pair();
        for i from 1 to 24 do {
            wait cycle;
            out("cycle ", i, "\n");
            // `slow.b` does not complete `fast.a`; `slow` sees `a` and
            // `b` in one period first, which is not a sequence.
            if i == 4 { emit fast.a; emit slow.b; };
            if i == 5 { emit slow.a; };
            if i == 6 { emit fast.b; };
            if i == 8 { emit slow.b; };
            if i % 2 == 0 { emit fast.clk; };
            if i % 3 == 0 { emit slow.clk; };
        };
    };
};
'>
