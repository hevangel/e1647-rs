// An alternation with an empty branch is rejected.
extend sys {
    run() is also {
        out("before\n");
        print "a" ~ "/a|/";
        out("unreachable\n");
    };
};
