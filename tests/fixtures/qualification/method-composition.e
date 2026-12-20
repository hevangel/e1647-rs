<'
struct counter_s {
    !value: uint = 3;
    bump(): uint is { return value; };
};
extend counter_s {
    bump() is also { result = result + 1; };
};
extend sys {
    counter: counter_s is instance;
    run() is also {
        out("E1647_RESULT bumped=", counter.bump(), "\n");
        out("E1647_DONE method-composition\n");
    };
};
'>