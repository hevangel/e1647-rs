-- Reduction operators are a non-goal and get their own diagnostic.
extend sys {
    run() is also {
        var v := 4'b10x1;
        out(|v);
    };
};
