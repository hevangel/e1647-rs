<'
-- QUAL-07 generation summary: every marker counts how many of the
-- generated samples satisfy a property that the hard constraints imply.
-- The counts do not depend on which values a generator draws.
type word_t: uint [2 .. 5];
type kind_t: [small, medium, large];
// The widest shapes of the summary: 6-bit relations next to a list size
// and an enumeral in one struct, and 8-bit relations (GEN-16).
struct item_s {
    addr: uint(bits: 6);
    next: uint(bits: 7);
    data: uint(bits: 6);
    kind: kind_t;
    words: list of word_t;
    keep addr in [32 .. 63];
    keep next == addr + 1;
    keep data != 0;
    keep data < addr;
    keep kind != medium;
    keep words.size() == 3;
};
struct wide_s {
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
        var samples: uint = 0;
        var addr_in_range: uint = 0;
        var next_follows: uint = 0;
        var data_below_addr: uint = 0;
        var words_sized: uint = 0;
        var words_in_range: uint = 0;
        var kind_allowed: uint = 0;
        var wide_relations: uint = 0;
        for i from 1 to 20 {
            var item: item_s;
            var wide: wide_s;
            gen item;
            gen wide;
            samples += 1;
            if item.addr >= 32 and item.addr <= 63 { addr_in_range += 1; };
            if item.next == item.addr + 1 { next_follows += 1; };
            if item.data != 0 and item.data < item.addr { data_below_addr += 1; };
            if item.words.size() == 3 { words_sized += 1; };
            if item.words.all(it < 2 or it > 5).size() == 0 { words_in_range += 1; };
            if item.kind == small or item.kind == large { kind_allowed += 1; };
            if wide.addr >= 128 and wide.addr <= 255 and wide.next == wide.addr + 1
                and wide.data != 0 and wide.data < wide.addr { wide_relations += 1; };
        };
        out("E1647_RESULT samples=", samples, "\n");
        out("E1647_RESULT addr_in_range=", addr_in_range, "\n");
        out("E1647_RESULT next_follows=", next_follows, "\n");
        out("E1647_RESULT data_below_addr=", data_below_addr, "\n");
        out("E1647_RESULT words_sized=", words_sized, "\n");
        out("E1647_RESULT words_in_range=", words_in_range, "\n");
        out("E1647_RESULT kind_allowed=", kind_allowed, "\n");
        out("E1647_RESULT wide_relations=", wide_relations, "\n");
        out("E1647_DONE generation-hard-summary\n");
    };
};
'>
