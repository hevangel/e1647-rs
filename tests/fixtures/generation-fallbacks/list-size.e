<'
-- GEN-16: a relation shape native generation used to miss on some seeds.
-- Every sample must satisfy all of the constraints.
type word_t: uint [2 .. 5];
struct item_s {
    addr: uint(bits: 6);
    next: uint(bits: 7);
    data: uint(bits: 6);
    words: list of word_t;
    keep addr in [32 .. 63];
    keep next == addr + 1;
    keep data != 0;
    keep data < addr;
    keep words.size() == 3;
};
extend sys {
    run() is also {
        var ok: uint = 0;
        for i from 1 to 20 {
            var item: item_s;
            gen item;
            if item.addr >= 32 and item.addr <= 63 and item.next == item.addr + 1
                and item.data != 0 and item.data < item.addr and item.words.size() == 3 { ok += 1; };
        };
        out("ok=", ok, "\n");
    };
};
'>
