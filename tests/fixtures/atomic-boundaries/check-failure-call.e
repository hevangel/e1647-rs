<'
// EX-04: a 'check that' failure action is permanently atomic. A wait
// reached through a called method is E0425; the effects before it are
// committed once, nothing after it runs, and the failure still counts.
struct helper_s {
    pause() is {
        wait [2] * cycle;
    };
};
extend sys {
    h: helper_s;
    run() is also {
        h = new helper_s;
        check that 1 == 2 else {
            out("BEFORE");
            h.pause();
            out("AFTER");
        };
        out("NEXT");
    };
};
'>
