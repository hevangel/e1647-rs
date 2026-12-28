type mode_t: [IDLE, BUSY];
struct item_s {
    x: int;
};
unit env {
    event tick;
    watcher() @tick is {
        wait cycle;
    };
    expect @tick => true((new item_s with { wait cycle; }).x == 0) else {
        dut_error("expect failed");
    };
    assume {@tick; true((new item_s with { if TRUE { sync; }; }).x == 0)} @tick else {
        dut_error("assume failed");
    };
    expect @tick => true((new item_s with { wait true(TRUE) @tick; }).x == 0)
        or true(select { 1: (new item_s with { sync @tick; }).x; } == 0);
    event changed is rise((new item_s with { sync; }).x == 0) @tick;
    mode: mode_t;
    when BUSY'mode {
        expect @tick => true((new item_s with { repeat { wait cycle; } until TRUE; }).x == 0);
    };
    expect @tick => true(evaluate bool { start watcher(); value = TRUE; });
    expect @tick => true((new item_s with { start watcher(); .x = 0; }).x == 0);
    event plain is true((new item_s with { .x = 1; }).x == 1) @tick;
    // EX-13: a call to a method that waits or syncs, directly or through
    // another call, is E0229. Methods that do not wait are fine.
    pause(): bool is {
        wait cycle;
        return TRUE;
    };
    pause_twice(): bool is {
        return pause();
    };
    quiet(): bool is {
        return TRUE;
    };
    expect @tick => true(pause());
    expect @tick => true(me.pause_twice());
    event paused is rise(pause_twice()) @tick;
    expect @tick => true(quiet());
};
