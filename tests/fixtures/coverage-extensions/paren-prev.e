-- `prev` stands for the option's earlier expression: the first extension
-- widens the base ignore filter, the second narrows the widened filter.
-- The effective filter ignores 1 (base) and 3 (first extension); the
-- second extension takes 0 back out, and 2 was never ignored.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..3], "", 1); }, ignore = n <= 1;
    };
    cover cg is also {
        item n using also (ignore = prev or n == 3);
    };
    cover cg is also {
        item n using also (ignore = prev and n != 0);
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 0 to 3 { n = i; emit cg; }; };
};
