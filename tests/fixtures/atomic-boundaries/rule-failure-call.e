<'
// EX-04: an expect failure action runs at the rule's verdict, outside
// any coroutine. A wait reached through a call is E0425, and a body
// that aborts before its dut_error still counts the rule failure.
struct helper_s {
    pause() is {
        wait [2] * cycle;
    };
};
extend sys {
    h: helper_s;
    start_ev: event;
    done_ev: event;
    expect @start_ev => eventually @done_ev else {
        out("RULE BEFORE");
        h.pause();
        dut_error("RULE AFTER");
    };
    run() is also {
        h = new helper_s;
        emit start_ev;
    };
};
'>
