-- LANG-29: a slice of a vector can be read but not assigned.
extend sys {
    run() is also {
        var a := 4'bh;
        out(a[0], "\n");
        a[1:0] = 2'bh;
    };
};
