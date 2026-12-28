<'
type ca: [RED, GREEN];
type cb: [RED, BLUE];
extend sys {
    run() is also {
        var untyped := RED;
        print RED;
        out((RED));
        var typed: cb = RED;
        typed = RED;
        out(typed == RED, GREEN);
    };
};
'>
