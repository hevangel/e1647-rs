extend sys {
    event pulse;
    !illegal_sample: bool = FALSE;
    !failures: uint = 0;
    expect (not true(illegal_sample)) @pulse else { failures += 1; };

    run() is also {
        emit pulse;
        wait [2]*cycle;
        illegal_sample = TRUE;
        emit pulse;
        wait [2]*cycle;
    };

    check() is also { out(failures, "\n"); };
};
