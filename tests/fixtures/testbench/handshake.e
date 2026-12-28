<'
// EX-05: do blocks until the driver takes the item and emits item_done;
// two sequences share the run, and one does a sub-sequence.
struct item_s { n: uint; keep n < 10; };
sequence main_seq using item = item_s, created_driver = drv;
sequence sub_seq using item = item_s, created_driver = unused_drv;
extend drv {
    event clk;
    run() is also { start bfm(); };
    bfm() @clk is {
        while TRUE {
            var item: item_s = get_next_item();
            out("drive ", item.n, "\n");
            wait [2]*cycle;
            out("driven ", item.n, "\n");
            emit item_done;
        };
    };
};
extend sub_seq {
    !req: item_s;
    body() @driver.clk is only {
        out("sub start\n");
        do req keeping { .n == 7 };
        do req keeping { .n == 8 };
        out("sub done\n");
    };
};
extend MAIN main_seq {
    !req: item_s;
    !child: sub_seq;
    body() @driver.clk is only {
        do req keeping { .n == 1 };
        out("first done\n");
        do child;
        do req keeping { .n == 2 };
        out("main done\n");
    };
};
extend sys {
    d: drv is instance;
    run() is also {
        for i from 1 to 14 { emit d.clk; wait cycle; };
        stop_run();
    };
};
'>
