extend sys {
    run() is also {
        set_config(message, max_count, 2);
        messagef(HIGH, "one %d", 1);
        message(HIGH, "two");
        messagef(HIGH, "three %d", 3);
    };
};
