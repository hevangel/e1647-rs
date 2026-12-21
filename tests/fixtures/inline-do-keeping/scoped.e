-- Inline `do <item> keeping { .. }` constraints are scoped to the
-- generated item: `it.f`, its `.f` shorthand and a bare item field all
-- name the item's field, while body locals, sequence fields and
-- `me.`-rooted paths are generation inputs read when the `do` starts.
-- The item type's own `keep` still holds alongside the block.
type kind_t: [READ, WRITE];
struct item_s {
    value: uint(bits: 3);
    kind: kind_t;
    keep value < 7;
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    !trans: item_s;
    !limit: uint;
    !mode: kind_t;
    body() is also {
        limit = 5;
        mode = WRITE;
        do trans keeping { it.value == 3 };
        out("it ", trans.value, "\n");
        do trans keeping { .value == 2; .kind == READ };
        out("dot ", trans.value, " ", trans.kind, "\n");
        var x: uint = 1;
        do trans keeping { value == x };
        out("local ", trans.value, "\n");
        do trans keeping { value == limit - 1; kind == mode };
        out("field ", trans.value, " ", trans.kind, "\n");
        do trans keeping { .value == me.limit };
        out("me ", trans.value, "\n");
        do trans keeping { .value in [x + 3..x + 3] };
        out("set ", trans.value, "\n");
    };
};
extend sys {
    !driver: driver_u;
};
