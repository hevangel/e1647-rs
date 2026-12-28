-- `using also` needs at least one option.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    cover cg is also {
        item n using also ();
    };
};
