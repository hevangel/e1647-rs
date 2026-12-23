extend sys {
    run() is also {
        set_config(message, verbosity, none, record, 5);
        message(LOW, "still printed");
    };
};
