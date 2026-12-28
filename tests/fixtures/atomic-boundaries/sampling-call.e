// EX-12: a sampled operand runs at the sampling point, outside any
// coroutine. A wait reached through a call is E0425.
// The static E0229 check follows calls by method name and skips a name
// that a non-waiting method also uses (EX-13), so this call reaches the
// run, which reports it as E0425.
struct other_s {
    pause(): bool is {
        return FALSE;
    };
};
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
