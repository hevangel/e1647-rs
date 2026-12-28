<'
// EX-04: starting a TCM does not consume time, so a failure action may
// start one. The started TCM runs in its own coroutine after the turn.
extend sys {
    watcher() @sys.any is {
        wait [1] * cycle;
        out("WATCHER");
    };
    run() is also {
        check that 1 == 2 else {
            start watcher();
            dut_error("FAILED");
        };
        out("NEXT");
    };
};
'>
