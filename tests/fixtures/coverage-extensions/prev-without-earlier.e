-- `prev` needs an earlier value of the same filter option.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..3], "", 1); }, ignore = n == 0;
    };
    cover cg is also {
        item n using also illegal = prev or n == 3;
    };
};
