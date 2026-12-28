struct item_s {
    x: int;
};
unit env {
    event tick;
    items: list of item_s;
    watcher() @tick is {
        wait cycle;
    };
    on tick {
        sync true(evaluate bool { start watcher(); value = TRUE; }) @tick;
    };
    on tick {
        wait [evaluate int { compute watcher(); value = 1; }] * @tick;
    };
    run() is also {
        check that 1 == 1 else {
            wait true((new item_s with { wait cycle; }).x == 0) @tick;
            sync rise((new item_s with { sync; }).x == 1) @tick;
            wait {@tick; true(evaluate bool { start watcher(); value = TRUE; })};
        };
    };
};
