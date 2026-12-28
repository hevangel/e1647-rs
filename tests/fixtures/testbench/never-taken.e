<'
// EX-05: a do whose driver never calls get_next_item() stays blocked, so
// the run ends at the cycle budget.
struct item_s { n: uint; };
sequence s_seq using item = item_s, created_driver = drv;
extend s_seq {
    !req: item_s;
    body() @sys.any is only { do req; out("not reached\n"); };
};
extend sys {
    d: drv is instance;
    check() is also { out("check phase\n"); };
};
'>
