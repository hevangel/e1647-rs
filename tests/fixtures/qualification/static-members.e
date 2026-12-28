<'
struct counter_s {
    static total: uint = 5;
    static get(): uint is { return total; };
};
extend sys {
    run() is also {
        out("E1647_RESULT static_total=", counter_s::total, "\n");
        out("E1647_RESULT static_get=", counter_s::get(), "\n");
        out("E1647_DONE static-members\n");
    };
};
'>