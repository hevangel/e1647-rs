-- A bit slice outside the vector is rejected.
extend sys {
    run() is also {
        out(8'b10x1[3:0], "\n");
        out(8'b10x1[8:4], "\n");
    };
};
