// TS-11: a shared enumerand where nothing supplies a type.
type a_t: [x, y];
type b_t: [z, x];
extend sys {
    v: b_t;
    run() is also {
        var s: set = [x];
        check that x in [x] else dut_error("never");
        print [x..x];
        check that v in [x] else dut_error("typed by the element");
        check that v in {x} else dut_error("typed by the element");
        check that x in [z..x] else dut_error("typed by the other bound");
    };
};
