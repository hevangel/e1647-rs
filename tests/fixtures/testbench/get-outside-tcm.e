<'
// EX-05: get_next_item() outside a TCM cannot block: E0961.
struct item_s { n: uint; };
sequence s_seq using item = item_s, created_driver = drv;
extend drv {
    check() is also {
        var a: item_s = get_next_item();
        out("not reached\n");
    };
};
extend sys {
    d: drv is instance;
};
'>
