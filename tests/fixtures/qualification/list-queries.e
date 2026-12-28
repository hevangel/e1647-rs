<'
extend sys {
    run() is also {
        var xs: list of uint = {3; 1; 2; 1};
        var all_positive: uint = 0;
        if xs.and_all(it > 0) { all_positive = 1; };
        out("E1647_RESULT count_one=", xs.count(it == 1), "\n");
        out("E1647_RESULT unique_count=", xs.unique().size(), "\n");
        out("E1647_RESULT sorted_first=", xs.sort().top0(), "\n");
        out("E1647_RESULT sorted_last=", xs.sort().top(), "\n");
        out("E1647_RESULT all_positive=", all_positive, "\n");
        out("E1647_DONE list-queries\n");
    };
};
'>