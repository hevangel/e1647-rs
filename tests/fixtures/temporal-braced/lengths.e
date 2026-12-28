<'
extend sys {
    event tick_e;
    event other_e;
    // Each "step" line opens a cycle: a TCM's line after "step n" shows it
    // resumed in cycle n.
    numeric() @sys.any is {
        wait [2]*cycle;
        out("numeric [2]\n");
        wait cycle;
        out("numeric cycle\n");
    };
    braced() @sys.any is {
        wait {[2]*cycle};
        out("braced [2]\n");
        wait {cycle};
        out("braced cycle\n");
        wait {cycle; cycle};
        out("braced sequence\n");
        wait {cycle} @sys.any;
        out("braced @sys.any\n");
    };
    explicit() @sys.any is {
        // `tick_e` already occurred in this cycle: it does not count.
        wait {[2]*cycle} @tick_e;
        out("braced @tick_e [2]\n");
        wait {cycle} @tick_e;
        out("braced @tick_e cycle\n");
        wait {cycle; cycle} @tick_e;
        out("braced @tick_e sequence\n");
    };
    clocked_numeric() @tick_e is {
        wait [2]*cycle;
        out("clocked numeric [2]\n");
        wait cycle;
        out("clocked numeric cycle\n");
    };
    clocked_braced() @tick_e is {
        wait {[2]*cycle};
        out("clocked braced [2]\n");
        wait {cycle};
        out("clocked braced cycle\n");
        wait {cycle; cycle};
        out("clocked braced sequence\n");
        wait {cycle} @other_e;
        out("clocked braced @other_e\n");
    };
    run() is also {
        start numeric();
        start braced();
        start explicit();
        start clocked_numeric();
        start clocked_braced();
        for i from 0 to 12 {
            emit tick_e;
            emit other_e;
            out("step ", i, "\n");
            wait cycle;
        };
    };
};
'>
