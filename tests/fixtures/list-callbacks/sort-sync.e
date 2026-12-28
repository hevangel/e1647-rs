<'
// EX-03: a sync reached from a sort key TCM resumes the sort.
extend sys {
    event ev;
    key(x: int): int @sys.any is {
        sync @ev;
        out("key ", x, "\n");
        return x;
    };
    ticker() @sys.any is {
        for i from 1 to 4 {
            wait cycle;
            emit ev;
        };
    };
    run() is also {
        start ticker();
        var l: list of int = {3; 1; 2};
        var m: list of int = l.sort(sys.key(it));
        out("sorted ", m, "\n");
    };
};
'>
