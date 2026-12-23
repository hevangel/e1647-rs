<'
-- GEN-16: a relation shape native generation used to miss on some seeds.
-- Every sample must satisfy all of the constraints.
type word_t: uint [2 .. 5];
struct item_s {
    addr: uint(bits: 8);
    next: uint(bits: 9);
    data: uint(bits: 8);
    keep addr in [128 .. 255];
    keep next == addr + 1;
    keep data != 0;
    keep data < addr;
};
extend sys {
    run() is also {
        var ok: uint = 0;
        for i from 1 to 20 {
            var item: item_s;
            gen item;
            if item.addr >= 128 and item.addr <= 255 and item.next == item.addr + 1
                and item.data != 0 and item.data < item.addr { ok += 1; };
        };
        out("ok=", ok, "\n");
    };
};
'>
