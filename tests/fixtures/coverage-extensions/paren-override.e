-- An `is also` extension adds an ignore filter and changes the goal and
-- weight of an item declared in the base group; options it does not name
-- (ranges, per_instance) keep their base values.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "low"); range([2..3], "high"); }, per_instance;
    };
    cover cg is also {
        item n using also (ignore = n == 0, at_least = 2, weight = 3);
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 0 to 3 { n = i; emit cg; }; };
};
