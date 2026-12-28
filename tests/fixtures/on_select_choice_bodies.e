struct item_s {
    x: int;
};
unit env {
    event tick;
    watcher() @tick is {
        wait cycle;
    };
    on tick {
        var a: int = select {
            1: (evaluate int { start watcher(); value = 1; });
        };
    };
    on tick {
        var b: int = select {
            1: (new item_s with { wait cycle; }).x;
            2: 5;
        };
    };
    on tick {
        var c: int = select {
            1: [0, 2 .. (evaluate int { compute watcher(); value = 4; })];
        };
    };
    on tick {
        var d: int = select {
            1: normal(0, (new item_s with { sync; }).x);
        };
    };
    on tick {
        var e: int = select {
            1: (select { 1: (evaluate int { start watcher(); value = 1; }); });
        };
    };
    on tick {
        var f: int = select {
            1: min;
            2: [1 .. 3];
        };
    };
    run() is also {
        check that 1 == 1 else {
            var g: int = select {
                1: (new item_s with { wait cycle; }).x;
            };
            var h: int = select {
                1: (evaluate int { var i: item_s = new item_s with { sync; }; value = i.x; });
            };
        };
    };
};
