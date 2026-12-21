-- A later extension overrides an item introduced by an earlier extension,
-- and the last `using also` value of an option wins. The extension that
-- extends `m` is declared before the base group: extensions merge after
-- every base declaration, in source order.
extend sys {
    event cg;
    !n: int = 0;
    cover cg is also {
        item n using also radix = HEX;
    };
    cover cg is {
        item n: int using ranges = { range([10..11], "", 1); range([12..15], "", 1); };
    };
    cover cg is also {
        item m: bool = n > 11 using at_least = 3;
    };
    cover cg is also {
        item m using also at_least = 5;
        item m using also at_least = 1, when = n != 12;
    };
    setup() is also { set_config(cover, mode, normal); };
    run() is also { for i from 10 to 13 { n = i; emit cg; }; };
};
