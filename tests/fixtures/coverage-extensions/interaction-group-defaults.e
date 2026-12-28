-- Group at_least/weight defaults apply to items without their own value;
-- a `using also` value counts as the item's own value, while a later group
-- default still changes the items that never set one.
extend sys {
    event cg;
    !n: int = 0;
    cover cg using at_least = 3 is {
        item n: int using ranges = { range([0..1], "", 1); };
        item flag: bool = n > 0;
    };
    cover cg using weight = 4 is also {
        item n using also at_least = 1, weight = 2;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 0 to 1 { n = i; emit cg; }; };
};
