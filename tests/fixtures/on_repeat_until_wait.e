unit env {
    event tick;
    watcher() @tick is {
        wait cycle;
    };
    on tick {
        repeat {
            wait cycle;
        } until TRUE;
    };
    on tick {
        while FALSE {
            repeat {
                compute watcher();
            } until TRUE;
        };
    };
    on tick {
        check that 1 == 1 else {
            sync;
        };
    };
};
