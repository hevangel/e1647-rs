-- A concatenation operand needs a known width.
extend sys {
    run() is also {
        var count: int = 3;
        out(%{8'b10x1, count}, "\n");
    };
};
