type mode_t: [red_mode, blue_mode];
struct controller_s {
    !mode: mode_t = red_mode;
    !trace: string = "";
    step(value: uint) @sys.any is {
        trace = append(trace, "B");
    };
    step(arg) is first { arg = arg + 1; };
    step(arg) is also { trace = append(trace, "A"); };
    when red_mode'mode {
        step(value: uint) @sys.any is only {
            wait [1]*cycle;
            check that value == 5;
            trace = append(trace, "R");
        };
    };
};
extend sys {
    !calls: uint = 0;
    worker: controller_s;
    worker_ref(): controller_s is { calls += 1; return worker; };
    run() is also {
        start worker_ref().red_mode'step(4);
        worker.mode = blue_mode;
        wait [4]*cycle;
        compute worker_ref().blue_mode'step(8);
        worker.mode = red_mode;
        compute worker_ref().red_mode'step(4);
        out(worker.trace, " ", calls, "\n");
    };
};
