<'
// EX-05: get_next_item() twice without item_done is E0960.
struct item_s { n: uint; };
sequence s_seq using item = item_s, created_driver = drv;
extend drv {
    run() is also { start bfm(); };
    bfm() @sys.any is {
        var a: item_s = get_next_item();
        out("got one\n");
        var b: item_s = get_next_item();
        out("not reached\n");
    };
};
extend s_seq {
    !req: item_s;
    body() @sys.any is only { do req; out("not reached\n"); };
};
extend sys {
    d: drv is instance;
    run() is also { wait [5]*cycle; stop_run(); };
};
'>
