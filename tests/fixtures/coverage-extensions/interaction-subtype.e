-- A when-subtype extension overrides the inherited item for instances of
-- the subtype only; the base type keeps the original options.
type ext_kind_t: [PLAIN, FILTERED];
struct ext_pkt {
    kind: ext_kind_t;
    !n: int = 0;
    event cg;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    when FILTERED ext_pkt {
        cover cg is also {
            item n using also ignore = n == 0;
        };
    };
    send(v: int) is { n = v; emit cg; };
};
extend sys {
    plain: ext_pkt;
    filtered: ext_pkt;
    keep plain.kind == PLAIN;
    keep filtered.kind == FILTERED;
    setup() is also { set_config(cover, mode, normal); };
    run() is also { plain.send(0); filtered.send(0); filtered.send(1); };
};
