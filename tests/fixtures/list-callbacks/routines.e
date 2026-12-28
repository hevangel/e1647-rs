<'
// EX-03: every expression-taking list routine resumes after a suspension,
// evaluating each item once, including nested callbacks and conditions.
struct packet {
    kind: uint;
    id: uint;
};
extend sys {
    calls: uint;
    slow(x: int): int is {
        calls += 1;
        wait [1] * cycle;
        return x;
    };
    report(label: string) is {
        out(label, " calls ", calls, "\n");
        calls = 0;
    };
    run() is also {
        calls = 0;
        var l: list of int = {3; 1; 2; 1};
        var h: bool = l.has(sys.slow(it) == 1);
        out(h, "\n");
        report("has");
        out(l.first(sys.slow(it) < 3), " ", l.last_index(sys.slow(it) == 3), "\n");
        report("first/last");
        out(l.count(sys.slow(it) > 1), " ", l.all(sys.slow(it) > 1), "\n");
        report("count/all");
        out(l.all_indices(sys.slow(it) == 1), "\n");
        report("all_indices");
        out(l.sort(sys.slow(it)), "\n");
        report("sort");
        out(l.sum(sys.slow(it)), " ", l.max_value(sys.slow(it)), " ", l.min_index(sys.slow(it)), "\n");
        report("sum/max/min");
        out(l.unique(sys.slow(it)), " ", l.all_different(sys.slow(it)), "\n");
        report("unique/all_different");
        var n: list of int = {1; 2};
        out(n.apply(n.sum(sys.slow(it) + index) + it), "\n");
        report("nested");
        if l.and_all(sys.slow(it) > 0) {
            out("positive\n");
        };
        report("if");
        var r: list of int = {4};
        r.resize(3, sys.slow(8));
        out(r, "\n");
        report("resize");
        var p: list of packet;
        for i from 1 to 3 {
            var one: packet = new packet;
            one.kind = i / 2;
            p.add(one);
        };
        var groups := p.split(sys.slow(it.kind));
        out(groups.size(), "\n");
        report("split");
        for each in l {
            out(n.apply(sys.slow(it) * 100), " ", it, "\n");
        };
        report("for each");
    };
};
'>
