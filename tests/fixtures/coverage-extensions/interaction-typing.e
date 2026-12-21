-- The type pass checks the folded option: `prev` composes with a
-- non-Boolean operand and the effective when filter is rejected.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); }, when = n >= 0;
    };
    cover cg is also {
        item n using also when = prev + 1;
    };
};
