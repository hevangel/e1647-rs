extend any_unit {
    user_message_handler() is also { out("hook\n"); };
};
extend sys {
    run() is also {
        set_config(message, log, FALSE);
        message(LOW, "hidden");
        out("visible\n");
        set_config(message, log, TRUE);
        message(LOW, "shown");
    };
};
