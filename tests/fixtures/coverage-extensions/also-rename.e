-- The derived item name is its extension identity and cannot change.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool;
        cross n, flag;
    };
    cover cg is also {
        cross n, flag using also name = "pairs";
    };
};
