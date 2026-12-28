extend sys {
    event cg;
    cover cg is {
        item n: uint using ranges = {
            range([0, 5 .. 3]);
        };
        item m: uint using ranges = {
            range([0, ]);
        };
    };
};
