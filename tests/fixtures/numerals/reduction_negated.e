-- A negated reduction operator reports the same code.
extend sys {
    run() is also {
        var v := 4'b10x1;
        out(~&v);
    };
};
