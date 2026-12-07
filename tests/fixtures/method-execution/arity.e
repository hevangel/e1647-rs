type mode_t: [red_mode, blue_mode];
struct worker_s {
    !mode: mode_t = red_mode;
    run_step(input_value: uint) @sys.any is {};
    static twice(input_value: uint): uint is { return input_value * 2; };
};
extend sys {
    worker: worker_s;
    bare(input_value: uint) is {};
    run() is also {
        bare();
        out(worker_s::twice(1, 2));
        worker.run_step();
        start worker.red_mode'run_step(1, 2);
        compute worker.red_mode'run_step();
    };
};
