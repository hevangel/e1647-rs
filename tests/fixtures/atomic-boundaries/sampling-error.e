// EX-13: a real evaluation error in a sampled operand (here a list
// index out of range, E0404) is reported once, not swallowed. The
// sample stays unknown, so the expect fails and the run goes on.
extend sys {
    tick: event;
    items: list of int;
    expect @tick => true(items[3] == 0) else {
        dut_error("expect failed");
    };
    run() is also {
        emit tick;
    };
};
