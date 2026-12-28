<'
// HDL-02: with `hdl_sync`, every e cycle runs the simulator two ticks. No
// step is scheduled by hand: waits and @sim events follow the HDL clock.
extend sys {
    event counted is change('sync_profile.count') @sim;
    on counted { out("counted\n"); };
    run() is also {
        hdl_load("PROFILE_DESIGN", "sync_profile", "xezim");
        hdl_sync(2);
        wait cycle;
        out("start: count ", 'sync_profile.count', "\n");
        'sync_profile.en' = 1;
        for i from 1 to 3 {
            wait cycle;
            out(i, ": count ", 'sync_profile.count', "\n");
        };
        'sync_profile.en' = 0;
        wait [2]*cycle;
        out("held: count ", 'sync_profile.count', "\n");
        hdl_finish();
        out("done\n");
    };
};
'>
