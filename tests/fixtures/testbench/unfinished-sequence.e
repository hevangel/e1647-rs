<'
// A sequence that waits for a clock nobody emits, with nothing to end the
// run phase, stops at the cycle budget.
struct item_s { n: uint; };
sequence idle_seq using item = item_s, created_driver = idle_driver;
extend idle_driver { event clk; };
extend idle_seq {
    body() @driver.clk is only { out("not reached\n"); };
};
extend sys {
    driver: idle_driver is instance;
    check() is also { out("check phase\n"); };
};
'>
