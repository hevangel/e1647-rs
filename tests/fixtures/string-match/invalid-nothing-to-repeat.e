// A quantifier that opens the expression has nothing to repeat.
extend sys {
    run() is also {
        out("before\n");
        print "ab" ~ "/+ab/";
        out("unreachable\n");
    };
};
