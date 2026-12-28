-- Folded options are validated against the target kind: a basic item has
-- no name option and a derived item has no ranges or per_instance option.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool;
        cross n, flag;
        transition n;
    };
    cover cg is also {
        item n using also name = "renamed";
        item cross_n__flag using also ranges = { range([0..1], "", 1); };
        transition n using also per_instance;
    };
};
