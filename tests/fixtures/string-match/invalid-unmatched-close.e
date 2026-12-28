// A closing parenthesis without an opening one is malformed.
extend sys {
    run() is also {
        out("before\n");
        print "ab" !~ "/ab)/";
        out("unreachable\n");
    };
};
