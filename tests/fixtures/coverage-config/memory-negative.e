extend sys {
    run() is also {
        set_config(memory, gc_threshold, -1);
    };
};
