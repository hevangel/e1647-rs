extend sys {
    run() is also {
        messagef(LOW, "x=%d h=%x %s%%", 10, 255, "ok");
        set_config(message, verbosity, low, show_level, TRUE);
        messagef(LOW, "kept %d", 1);
        messagef(HIGH, "dropped %d", 2);
        message(MEDIUM, "dropped too");
    };
};
