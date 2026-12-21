struct item_s {
    x: int;
    keep x == select {
        1: (evaluate int { wait cycle; value = 1; });
    };
};
unit env {
    event tick;
    watcher() @tick is {
        var a: int = select {
            1: (evaluate int { sync; value = 1; });
            2: 5;
        };
        var b: int = select {
            1: [0, 2 .. (evaluate int { wait cycle; value = 4; })];
            2: normal(0, (evaluate int { return; }));
        };
        var c: int = select {
            1: (select { 1: (evaluate int { sync @tick; value = 1; }); });
        };
        wait true(select { 1: (evaluate bool { wait cycle; value = TRUE; }); }) @tick;
        var d: item_s = new item_s with {
            .x = select { 1: (evaluate int { sync; value = 2; }); };
        };
        var e: int = select {
            1: (evaluate int { start watcher(); value = 1; });
            2: min;
        };
    };
    expect @tick => true(select { 1: (evaluate bool { sync; value = TRUE; }); }) else {
        dut_error("failed");
    };
};
