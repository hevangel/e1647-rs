// GEN-10: a hard constraint of the enclosing instance's active `when`
// view that contradicts the generated struct's own constraint makes the
// explicit `gen` fail instead of being skipped.
type mode_t: [X, Y];
struct inner_s {
    v: uint(bits: 4);
    keep v > 5;
};
struct outer_s {
    m: mode_t;
    p: inner_s;
    when X'm outer_s {
        keep p.v == 3;
    };
};
extend sys {
    run() is also {
        var o: outer_s = new;
        o.m = X;
        gen o.p;
        out("bypassed ", o.p.v, "\n");
    };
};
