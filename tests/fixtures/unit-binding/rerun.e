-- rerun() (28.3.5.1): sys is deactivated at the end of the tick it
-- calls rerun() in (its main run() plan is removed, quit() runs) and
-- reactivated at the start of the next cycle (run() runs again). The
-- TCM started on the worker survives sys's rerun; the worker's own
-- rerun() removes it. Two requests in one tick are one rerun.
struct worker_s {
    tick() @sys.any is {
        while TRUE { wait cycle; out("tick\n"); };
    };
    run() is also { out("worker run\n"); };
    quit() is also { out("worker quit\n"); };
};
extend sys {
    !w: worker_s;
    !count: uint;
    run() is also {
        count += 1;
        out("sys run ", count, "\n");
        if count == 1 {
            w = new;
            start w.tick();
        };
        wait cycle;
        if count < 3 { rerun(); };
        wait [2] * cycle;
        out("sys end ", count, "\n");
        w.rerun();
        w.rerun();
        wait [2] * cycle;
        out("after worker rerun\n");
        stop_run();
    };
    quit() is also { out("sys quit ", count, "\n"); };
};
