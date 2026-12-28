<'
extend sys {
    event a;
    expect @a exec { wait cycle; } else dut_error("x");
    w() @any is {
        wait @a exec { sync; };
    };
};
'>
