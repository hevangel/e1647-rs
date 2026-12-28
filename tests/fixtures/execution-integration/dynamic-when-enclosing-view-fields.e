// GEN-10: sibling `when` views that each declare a struct field `q`
// constrain only their own slot when a view method regenerates it.
type mode_t: [X, Y];
struct inner_s {
    v: uint(bits: 4);
};
struct outer_s {
    m: mode_t;
    n: mode_t;
    keep m == X;
    keep n == Y;
    when X'm outer_s {
        q: inner_s;
        keep q.v == 3;
        regen_x() is {
            gen q;
            out("x ", q.v, "\n");
        };
    };
    when Y'n outer_s {
        q: inner_s;
        keep q.v == 5;
        regen_y() is {
            gen q;
            out("y ", q.v, "\n");
        };
    };
};
extend sys {
    run() is also {
        var o: outer_s;
        gen o;
        for i from 1 to 3 {
            o.regen_x();
            o.regen_y();
        };
    };
};
