<'
// EX-03: a clause 33 blocking call in a list callback is E0421 and the
// message names the callback boundary.
extend sys {
    s: semaphore;
    take(x: int): int is {
        s.down();
        return x;
    };
    run() is also {
        s = new semaphore;
        var l: list of int = {1; 2};
        var t: int = l.sum(sys.take(it));
        out("AFTER SUM ", t);
    };
};
'>
