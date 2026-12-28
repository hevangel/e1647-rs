<'
// EX-04: generation is a single-state action; a wait reached from a
// constraint is E0425 and the generated value is never committed.
struct p_s {
    v: uint;
    keep v == sys.slow();
};
extend sys {
    slow(): uint is {
        wait [1] * cycle;
        return 3;
    };
    run() is also {
        var p: p_s;
        gen p;
        out("V ", p.v);
    };
};
'>
