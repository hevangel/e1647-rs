// TMP-08: each @sim trigger form against a live session. Every step drives
// the inputs, lets one tick pass, and reaches the next simulator sampling
// point (a virtual cycle boundary). The first sampling point with the
// session loaded only establishes the edge baselines.
extend sys {
    event any_edge is rise('sim_triggers.a') @sim or fall('sim_triggers.b') @sim;
    event every is cycle @sim;
    event level is true('sim_triggers.count' == 2) @sim;
    event guarded is (rise('sim_triggers.clk') and true('sim_triggers.en' == 1)) @sim;
    event either is (fall('sim_triggers.a') or true('sim_triggers.b' == 0)) @sim;
    -- `and` binds tighter than `or`: (rise and level) or fall.
    event mixed is (rise('sim_triggers.clk') and true('sim_triggers.en' == 1)
        or fall('sim_triggers.b')) @sim;
    !n: uint;
    on any_edge { out("step ", n, ": any_edge\n"); };
    on every { out("step ", n, ": every\n"); };
    on level { out("step ", n, ": level\n"); };
    on guarded { out("step ", n, ": guarded\n"); };
    on either { out("step ", n, ": either\n"); };
    on mixed { out("step ", n, ": mixed\n"); };
    drive(a: uint, b: uint, en: uint, clk: uint) @sys.any is {
        'sim_triggers.a' = a;
        'sim_triggers.b' = b;
        'sim_triggers.en' = en;
        'sim_triggers.clk' = clk;
        hdl_run(1);
        n = n + 1;
        wait cycle;
    };
    run() is also {
        hdl_load("PROFILE_DESIGN", "sim_triggers", "xezim");
        hdl_run(1);
        drive(0, 1, 0, 0);
        drive(1, 1, 0, 1);
        drive(1, 0, 1, 0);
        drive(0, 0, 1, 1);
        drive(1, 1, 1, 0);
        hdl_finish();
        n = n + 1;
        wait cycle;
        out("done\n");
    };
};
