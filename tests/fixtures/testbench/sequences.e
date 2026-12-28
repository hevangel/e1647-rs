<'
// Two TCM sequence bodies run beside each other and a driver's TCM, each
// on its own driver's clock. stop_run() ends the run phase; extract,
// check, quit and finalize still follow.
struct packet_s { n: uint; keep n < 10; };
struct frame_s { n: uint; keep n > 100 and n < 110; };
sequence packet_seq using item = packet_s, created_driver = packet_driver;
sequence frame_seq using item = frame_s, created_driver = frame_driver;

extend packet_driver {
    event clk;
    !sent: uint;
    bfm() @sys.any is {
        while TRUE {
            var item: packet_s = get_next_item();
            out("packet driven ", item.n, "\n");
            emit item_done;
        };
    };
    run() is also { start bfm(); out("packet driver run\n"); start monitor(); };
    monitor() @clk is { while TRUE { wait cycle; out("  packet clk\n"); }; };
    check() is also { out("packet driver check: ", sent, "\n"); };
};
extend frame_driver {
    event clk;
    !sent: uint;
    bfm() @sys.any is {
        while TRUE {
            var item: frame_s = get_next_item();
            out("frame driven ", item.n, "\n");
            emit item_done;
        };
    };
    run() is also { start bfm(); out("frame driver run\n"); };
};
extend packet_seq {
    !req: packet_s;
    body() @driver.clk is only {
        for i from 0 to 1 {
            do req keeping { .n == 3 };
            driver.sent += 1;
            out("packet ", req.n, "\n");
            wait cycle;
        };
        out("packet sequence done\n");
    };
};
extend frame_seq {
    !req: frame_s;
    body() @driver.clk is only {
        for i from 0 to 1 {
            do req keeping { .n == 105 };
            driver.sent += 1;
            out("frame ", req.n, "\n");
            wait [2]*cycle;
        };
        out("frame sequence done\n");
    };
};
extend sys {
    pd: packet_driver is instance;
    fd: frame_driver is instance;
    run() is also {
        out("sys run\n");
        for i from 0 to 5 {
            out("cycle ", i, "\n");
            emit pd.clk;
            emit fd.clk;
            wait cycle;
        };
        stop_run();
    };
    extract() is also { out("extract\n"); };
    check() is also { out("check: ", pd.sent, " ", fd.sent, "\n"); };
    quit() is also { out("quit\n"); };
    finalize() is also { out("finalize\n"); };
};
'>
