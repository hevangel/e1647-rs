-- An extension override cannot restate the type or sampled expression.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    cover cg is also {
        item n: int = n using also at_least = 2;
    };
};
