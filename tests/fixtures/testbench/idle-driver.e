<'
// EX-05: items offered from two TCMs of one sequence reach the driver in
// request order. When only the idle driver is left, the run phase ends
// without stop_run() and the post-run phases follow.
struct item_s { n: uint; keep n < 100; };
sequence s_seq using item = item_s, created_driver = drv;
extend drv {
    run() is also { start bfm(); };
    bfm() @sys.any is {
        while TRUE {
            var item: item_s = get_next_item();
            out("drive ", item.n, "\n");
            wait cycle;
            emit item_done;
        };
    };
};
extend s_seq {
    !req: item_s;
    !other: item_s;
    side() @sys.any is {
        do other keeping { .n == 20 };
        out("side done\n");
    };
    body() @sys.any is only {
        start side();
        do req keeping { .n == 10 };
        out("first done\n");
        do req keeping { .n == 11 };
        out("body done\n");
    };
};
extend sys {
    d: drv is instance;
    check() is also { out("check phase\n"); };
};
'>
