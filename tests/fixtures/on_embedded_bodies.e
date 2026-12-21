struct item_s {
    x: int;
};
unit env {
    event tick;
    watcher() @tick is {
        wait cycle;
    };
    helper(): int is {
        return 1;
    };
    on tick {
        var a: int = evaluate int { start watcher(); value = 1; };
    };
    on tick {
        if TRUE {
            out(evaluate { compute watcher(); value = 2; });
        };
    };
    on tick {
        var i: item_s = new item_s with { wait cycle; };
    };
    on tick {
        var j: item_s = new item_s with {
            .x = evaluate int { start watcher(); value = 3; };
        };
    };
    on tick {
        var k: item_s = new item_s with {
            check that .x == 0 else {
                sync;
            };
        };
    };
    on tick {
        var b: int = evaluate int {
            check that TRUE else {
                start watcher();
            };
            value = helper();
        };
    };
    run() is also {
        check that 1 == 1 else {
            var l: item_s = new item_s with { wait cycle; };
            var m: int = evaluate int { sync; value = 1; };
        };
    };
};
