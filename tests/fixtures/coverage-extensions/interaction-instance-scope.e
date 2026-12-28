-- Without per_unit_instance an instance filter override is rejected with
-- the same scope diagnostic as a base declaration.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    cover cg is also {
        item n using also instance_ignore = n == 0;
    };
};
