<'
extend sys {
    event a;
    event b;
    event clk;
    expect detach({@a; @b}) else dut_error("never");
    -- A detached operand that is the whole expression runs from its start.
    w() @any is {
        wait detach({@a; @b});
        out("detached sequence matched");
        sync detach(@b @clk);
        out("detached clocked atom matched");
    };
    run() is also {
        start w();
        wait cycle;
        emit a;
        wait cycle;
        emit b;
        wait cycle;
        out("cycle");
        emit b;
        wait cycle;
        out("cycle");
        emit clk;
        wait [2]*cycle;
    };
};
'>
