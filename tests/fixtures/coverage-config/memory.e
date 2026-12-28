extend sys {
    run() is also {
        set_config(memory, gc_threshold, 100M);
        set_config_max(memory, gc_threshold, 1K);
        out("ok\n");
    };
};
