<'
// EX-03: a clause 33 blocking call reached from a list callback parks the
// TCM and resumes the traversal at the same item.
extend sys {
    s: semaphore;
    take(x: int): int is {
        s.down();
        out("took ", x, "\n");
        return x;
    };
    giver() @sys.any is {
        for i from 1 to 2 {
            wait cycle;
            s.up();
        };
    };
    run() is also {
        s = new semaphore;
        start giver();
        var l: list of int = {1; 2};
        out("sum ", l.sum(sys.take(it)), "\n");
    };
};
'>
