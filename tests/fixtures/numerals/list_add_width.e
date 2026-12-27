-- add() on a sized list checks the vector's width.
extend sys {
    run() is also {
        var l: list of uint(bits: 4);
        l.add(8'b0000h001);
        out(l[0], "\n");
        l.add(5'b1h000);
        out("not reached\n");
    };
};
