-- `using also` is only valid in an `is also` extension, even when the
-- item is declared earlier in the same base group.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item n using also (at_least = 2);
    };
};
