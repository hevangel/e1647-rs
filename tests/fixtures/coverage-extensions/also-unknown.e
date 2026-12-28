-- Targets must be declared earlier in the merged group: an unknown name,
-- an item that only a later extension declares, a transition over a source
-- with no transition, and the default name of a renamed cross.
extend sys {
    event cg;
    !n: int = 0;
    !flag: bool = FALSE;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool;
        cross n, flag using name = "pairs";
    };
    cover cg is also {
        item missing using also at_least = 2;
        item late using also at_least = 2;
        transition flag using also at_least = 2;
        item cross_n__flag using also at_least = 2;
    };
    cover cg is also {
        item late: bool = flag;
    };
};
