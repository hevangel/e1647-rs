-- `prev` only composes Boolean filter options, and never appears in the
-- base declaration of an option.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..3], "", 1); }, at_least = 2;
    };
    cover cg is also {
        item n using also at_least = prev;
    };
};
