<'
// EX-04: coverage observation takes its sample in one state; a wait
// reached from a cover item expression is E0425.
extend sys {
    ev: event;
    slow(): uint is {
        wait [1] * cycle;
        return 1;
    };
    cover ev is {
        item y: uint = slow();
    };
    setup() is also {
        set_config(cover, mode, normal);
    };
    run() is also {
        emit ev;
        out("AFTER EMIT");
    };
};
'>
