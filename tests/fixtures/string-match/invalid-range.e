// A bracket range must run from the lower to the higher character.
extend sys {
    run() is also {
        out("before\n");
        print "m" ~ "/[z-a]/";
        out("unreachable\n");
    };
};
