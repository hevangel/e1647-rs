<'
extend sys {
    run() is also {
        var values: list of real;
        var bound: real = values.min_value();
        out("E1647_RESULT empty_real_min=", bound, "\n");
        out("E1647_DONE part2-real-min\n");
    };
};
'>
