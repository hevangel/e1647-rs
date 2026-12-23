extend sys {
    run() is also {
        set_config(message, show_level, TRUE);
        message(LOW, "a");
        message(HIGH, "b", " ", 7);
        set_config(message, show_level, FALSE);
        message(HIGH, "c");
    };
};
