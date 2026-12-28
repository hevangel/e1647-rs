<'
// EX-03: a wait reached from an apply expression suspends the TCM. The
// traversal resumes at the same item over the snapshot taken at entry, so
// completed items are not replayed although another TCM changes the list.
extend sys {
    calls: uint;
    l: list of int;
    slow(x: int): int is {
        calls += 1;
        out("item ", x, "\n");
        wait [1] * cycle;
        return x * 10;
    };
    mutator() @sys.any is {
        l.add(99);
        l[1] = 50;
        out("mutated ", l, "\n");
    };
    run() is also {
        calls = 0;
        l = {1; 2; 3};
        start mutator();
        var it: int = 7;
        var m: list of int = l.apply(sys.slow(it) + index);
        out("apply ", m, " it ", it, " calls ", calls, "\n");
        out("list ", l, "\n");
    };
};
'>
