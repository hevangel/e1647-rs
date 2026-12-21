// GEN-10: explicit generation inside an instance whose `when` views are
// active honours the constraints those views declare (nested views
// included), not only the nominal type's constraints. Every printed value
// is fixed by the constraints, so the output is backend independent.
type mode_t: [X, Y];
struct inner_s {
    v: uint(bits: 4);
    u: uint(bits: 4);
};
struct item_s {
    v: uint(bits: 4);
};
struct outer_s {
    m: mode_t;
    n: mode_t;
    k: uint(bits: 4);
    p: inner_s;
    !pool: list of item_s;
    c: item_s;
    keep m == X;
    keep c chosen_from read_only(pool);
    when X'm outer_s {
        keep p.v <= 3;
        keep k > 10;
        keep c.v == 3;
        keep soft p.u == 4;
        when Y'n outer_s {
            keep k < 12;
        };
    };
    when Y'n outer_s {
        keep p.v >= 3;
    };
    regen() is {
        gen p;
        gen k;
        gen m;
        out("method ", m, n, " ", p.v, " ", p.u, " ", k, "\n");
    };
};
extend sys {
    run() is also {
        var o: outer_s = new;
        for each in [1, 3, 5] {
            var e: item_s = new;
            e.v = it;
            o.pool.add(e);
        };
        o.m = X;
        o.n = Y;
        for i from 1 to 3 {
            gen o.p;
            gen o.c;
            out("path ", o.p.v, " ", o.p.u, " ", o.c.v, "\n");
            o.regen();
        };
    };
};
