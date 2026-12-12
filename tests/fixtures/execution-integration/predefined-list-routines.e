struct item_s {
    !code: uint;
    !data: string;
    !initialized: uint;
    init() is also { initialized = 1; };
};
extend sys {
    !items: list (key: it.code) of item_s;
    !codes: list (key: it) of uint;
    run() is also {
        var original: item_s = new item_s with { code = 3; data = "original"; };
        var later: item_s = new item_s with { code = 3; data = "later"; };
        items.add(original);
        items.insert(0, later);
        out(items.key(3).data, " ", items.key_index(3), " ");
        items.delete(1);
        out(items.key(3).data, " ", items.key_index(3), " ",
            items.key(8) == NULL, " ", codes.key(8), "\n");
        items[0] = original;
        var xs: list of int = {3; 8; 4};
        var ys := xs.apply(it * 2 + index);
        ys[0] = 25;
        out(ys, " ", xs, " ", xs.apply(it > 4), "\n");
        var no_items: list of int;
        out(no_items.apply(it + 1), "\n");
        var different: item_s = new item_s with { code = 4; data = "different"; };
        items.add(later);
        items.add(different);
        items.add(original);
        var groups := items.split(it.code);
        out(groups.size(), " ", groups[0].value.size(), " ", groups[1].value[0].data, " ",
            groups[2].value[0].data, " ", groups[0].value[0] == original, "\n");
        groups[0].value.delete(0);
        out(groups[0].value.size(), " ", items.size(), " ", items[0] == original, "\n");
    };
};
