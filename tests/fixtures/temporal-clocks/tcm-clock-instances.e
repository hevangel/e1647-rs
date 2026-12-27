<'
// Each instance's TCM counts the occurrences of its own clock: `fast` is
// emitted on even cycles, `slow` on every third cycle.
unit worker_u {
    event clk;
    !id: string;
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
        for i from 1 to 24 do {
            wait cycle;
            out("cycle ", i, "\n");
            if i % 2 == 0 { emit fast.clk; };
            if i % 3 == 0 { emit slow.clk; };
        };
    };
};
'>
