// A brace after an atom must hold {n}, {n,} or {n,m}.
extend sys {
    run() is also {
        out("before\n");
        print "a{x}" ~ "/a{x}/";
        out("unreachable\n");
    };
};
