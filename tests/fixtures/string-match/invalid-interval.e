// An interval whose maximum is below its minimum is malformed.
extend sys {
    run() is also {
        out("before\n");
        print "aa" ~ "/a{4,2}/";
        out("unreachable\n");
    };
};
