extend sys {
    run() is also {
        set_config(message, max_count, 2);
        message(LOW, "a");
        message(LOW, "b");
        message(LOW, "c");
        set_config_max(message, max_count, 3);
        message(LOW, "d");
        message(LOW, "e");
        set_config_max(message, max_count, 1);
        message(LOW, "f");
    };
};
