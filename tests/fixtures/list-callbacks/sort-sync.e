<'
// EX-03: a sync reached from a sort key expression is E0425.
extend sys {
    ev: event;
    key(x: int): int is {
        sync @ev;
        return x;
    };
    run() is also {
        var l: list of int = {3; 1; 2};
        var m: list of int = l.sort(sys.key(it));
        out("AFTER SORT ", m.size());
    };
};
'>
