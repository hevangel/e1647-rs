<'
extend sys {
    event a;
    event b;
    event clk;
    -- The delay ends one unit after `a`; the next item, `b`, is sampled
    -- in the cycle after that.
    expect @a => {delay(1); @b} else dut_error("no b two cycles after a");
    expect @b => {delay(1); @a} else dut_error("no a one unit after b");
    !units: uint = 2;
    head() @any is {
        wait delay(units);
        out("head resumed");
        wait delay(0);
        out("delay(0) did not wait");
        wait {delay(1); delay(1)};
        out("two delays resumed");
        wait {@a; delay(2)};
        out("two after a");
    };
    clocked() @clk is {
        wait delay(3);
        out("clocked TCM: three units, not three clocks");
    };
    run() is also {
        start head();
        start clocked();
        emit clk;
        for i from 0 to 9 {
            out("step ", i);
            if i == 5 then { emit a; };
            if i == 7 then { emit b; };
            wait cycle;
        };
    };
};
'>
