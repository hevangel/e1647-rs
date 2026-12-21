extend sys {
    event cg;
    cover cg is {
        item x: real using ranges = {
            range([0.0, 2.0 .. 1.0]);
        };
    };
};
