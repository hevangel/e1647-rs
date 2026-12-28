-- Two crosses over the same sources must be extended by name.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool;
        cross n, flag using name = "first";
        cross n, flag using name = "second";
    };
    cover cg is also {
        cross n, flag using also at_least = 2;
        item second using also at_least = 3;
    };
};
