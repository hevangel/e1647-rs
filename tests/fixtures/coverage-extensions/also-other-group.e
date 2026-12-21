-- A `using also` entry only reaches items of the group it extends.
extend sys {
    event cg;
    event other;
    !n: int = 0;
    cover cg is {
        item n: int using ranges = { range([0..1], "", 1); };
    };
    cover other is {
        item flag: bool = n > 0;
    };
    cover other is also {
        item n using also at_least = 2;
    };
};
