<'
// Two TCMs that emit their own sampling event after each occurrence never
// let the cycle end; the cycle budget stops them.
extend sys {
    event clk;
    !left: uint = 0;
    ping() @clk is {
        while TRUE {
            wait cycle;
            left = left + 1;
            emit clk;
        };
    };
    run() is also {
        start ping();
        start ping();
        wait cycle;
        emit clk;
        wait cycle;
        emit clk;
        wait [2]*cycle;
        out("done\n");
    };
};
'>
