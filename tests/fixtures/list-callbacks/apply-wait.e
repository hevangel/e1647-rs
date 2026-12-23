<'
// EX-03: a list callback is permanently atomic. A wait reached from an
// apply expression is E0425 and no item result is committed.
extend sys {
    slow(x: int): int is {
        wait [1] * cycle;
        return x + 1;
    };
    run() is also {
        var l: list of int = {1; 2; 3};
        var m: list of int = l.apply(it + sys.slow(it));
        out("AFTER APPLY ", m.size());
    };
};
'>
