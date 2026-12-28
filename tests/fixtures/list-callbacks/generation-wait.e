<'
// EX-03: list callbacks add no continuation to an atomic region: a wait
// reached from a callback in post_generate() is still E0425.
extend sys {
    m: list of int;
    slow(x: int): int is {
        wait [1] * cycle;
        return x;
    };
    post_generate() is also {
        var l: list of int = {1; 2};
        m = l.apply(sys.slow(it));
    };
    run() is also {
        out("unreached\n");
    };
};
'>
