// EX-12: a sampled operand runs at the sampling point, outside any
// coroutine. A wait reached through a call is E0425.
struct helper_s {
    pause(): bool is {
        wait [2] * cycle;
        return TRUE;
    };
};
extend sys {
    h: helper_s;
    tick: event;
    expect @tick => true(h.pause()) else {
        dut_error("expect failed");
    };
    run() is also {
        h = new helper_s;
        emit tick;
    };
};
