<'
extend sys {
    event clk;
    !items: list of uint;
    expect change(items) @clk else dut_error("unused");
    run() is also {
        emit clk;
        wait cycle;
    };
};
'>
