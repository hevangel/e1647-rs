template struct timer_s of (<ticks'exp>: uint) {
    !elapsed: bool = FALSE;
    worker() @sys.any is {
        wait [<ticks'exp>]*cycle;
        sync true(<ticks'exp> == 2);
        elapsed = TRUE;
    };
};
extend sys {
    !timer: timer_s of (2);
    run() is also {
        start timer.worker();
        wait [6]*cycle;
        out(timer.elapsed, "\n");
    };
};
