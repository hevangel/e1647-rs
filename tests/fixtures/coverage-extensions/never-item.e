-- `never` is not a coverage option keyword (2019 Table 8 has no `never`),
-- so it stays rejected in item, derived and override option positions.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); }, never = n == 0;
        item flag: bool;
        cross n, flag using never = flag;
    };
    cover cg is also {
        item flag using also never = flag;
        transition flag using never = flag;
    };
};
