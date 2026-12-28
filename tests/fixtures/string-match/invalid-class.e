// Only the POSIX character-class names are accepted in brackets.
extend sys {
    run() is also {
        out("before\n");
        print "w" ~ "/[[:vowel:]]/";
        out("unreachable\n");
    };
};
