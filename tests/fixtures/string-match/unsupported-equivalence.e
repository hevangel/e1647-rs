// Equivalence classes inside brackets are reported, not guessed.
extend sys {
    run() is also {
        out("before\n");
        print "e" ~ "/[[=e=]]/";
        out("unreachable\n");
    };
};
