<'
extend sys {
    event a;
    !units: int = -1;
    pause() @any is { wait cycle; };
    expect @a exec { compute pause(); } else dut_error("x");
    w() @any is {
        wait delay(units);
    };
    run() is also {
        start w();
        emit a;
        wait [2]*cycle;
    };
};
'>
