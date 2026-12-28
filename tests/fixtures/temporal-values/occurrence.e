<'
struct box_s {
    !v: uint;
};
extend sys {
    event clk;
    !x: uint;
    !items: list of uint;
    !held: box_s;
    !other: box_s;
    -- Each operand under `@clk` is read when `clk` is emitted. The writes
    -- after the `emit`, in the same cycle, do not reach the sample.
    expect @clk => true(x == 0) @clk else dut_error("the second clk saw x");
    expect true(x == 1) @clk else dut_error("x was not 1 at clk");
    expect true(items.size() == 1) @clk else dut_error("list was not sampled");
    expect true(held.v == 7) @clk else dut_error("alias was not sampled");
    expect rise(x) @clk else dut_error("no rise of x at clk");
    pre_generate() is also { held = new box_s; other = new box_s; };
    variables() @any is {
        wait true(x == 1) @clk;
        out("variable sample held");
    };
    lists() @any is {
        wait true(items.size() == 1) @clk;
        out("list sample held");
    };
    -- A local alias of the list and of an object reads the shared value
    -- at the sampling point.
    aliases() @any is {
        var seen: list of uint = items;
        var obj: box_s = held;
        wait true(seen.size() == 1 and obj.v == 7) @clk;
        out("alias sample held");
    };
    edges() @any is {
        wait rise(x) @clk;
        out("edge read at the second clk");
    };
    run() is also {
        start variables();
        start lists();
        start aliases();
        start edges();
        wait cycle;
        emit clk;
        wait cycle;
        x = 1;
        items.add(5);
        held.v = 7;
        emit clk;
        x = 0;
        items.clear();
        held.v = 0;
        held = other;
        wait [3]*cycle;
    };
};
'>
