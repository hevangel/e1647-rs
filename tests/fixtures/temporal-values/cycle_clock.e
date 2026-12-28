<'
extend sys {
    event a;
    !x: uint;
    -- Without an explicit event the operand is read at the cycle close, so
    -- it sees the write made after the `emit`; the recorded result of an
    -- earlier cycle does not change with the variable.
    expect @a => true(x == 0) else dut_error("read at the close, not at the emit");
    w() @any is {
        wait {true(x == 2); cycle; true(x == 3)};
        out("history of x kept");
    };
    run() is also {
        start w();
        emit a;
        x = 1;
        wait cycle;
        x = 2;
        wait cycle;
        x = 9;
        wait cycle;
        x = 3;
        wait [3]*cycle;
    };
};
'>
