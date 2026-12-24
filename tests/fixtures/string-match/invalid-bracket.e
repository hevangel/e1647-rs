// A bracket expression that never closes is malformed.
extend sys {
    run() is also {
        out("before\n");
        print "a" ~ "/[abc/";
        out("unreachable\n");
    };
};
