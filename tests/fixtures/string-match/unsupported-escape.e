// Escapes outside the AWK set (here `\d`) are reported, not guessed.
extend sys {
    run() is also {
        out("before\n");
        print "42" ~ "/\\d+/";
        out("unreachable\n");
    };
};
