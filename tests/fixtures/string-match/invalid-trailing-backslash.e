// A backslash that ends the expression escapes nothing.
extend sys {
    run() is also {
        out("before\n");
        print "a" ~ "/a\\/";
        out("unreachable\n");
    };
};
