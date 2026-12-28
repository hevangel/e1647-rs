extend any_unit {
    user_message_handler() is also { out("hook\n"); };
};
extend sys {
    run() is also {
        set_config(message, verbosity, medium);
        message(LOW, "a");
        message(MEDIUM, "b");
        message(HIGH, "c");
        set_config(message, verbosity, none);
        message(LOW, "d");
        set_config(message, verbosity, low);
        message(LOW, "e");
        message(MEDIUM, "f");
    };
};
