<'
// EX-03: callbacks that call non-suspending methods run once per item, in
// order, and leave the receiver list untouched (positive fixture).
extend sys {
    calls: uint;
    bump(x: int): int is {
        calls += 1;
        return x * 2;
    };
    run() is also {
        calls = 0;
        var l: list of int = {1; 2; 3};
        var m: list of int = l.apply(sys.bump(it));
        out("APPLY ", m, " CALLS ", calls);
        var h: bool = l.has(sys.bump(it) == 4);
        out("HAS ", h, " CALLS ", calls);
        var t: int = l.sum(sys.bump(it));
        out("SUM ", t, " L ", l);
        wait [1] * cycle;
        out("AFTER WAIT");
    };
};
'>
