// An AWK-style group that is never closed is malformed.
extend sys {
    run() is also {
        out("before\n");
        print "ab" ~ "/(ab/";
        out("unreachable\n");
    };
};
