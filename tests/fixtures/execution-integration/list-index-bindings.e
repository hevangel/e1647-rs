extend sys {
    run() is also {
        var xs: list of int = {8; 2; 5};
        var index: int = 40;
        out(xs.all_indices(it > index), " ", xs.last_index(index < 2), " ",
            xs.min(index - it), " ", xs.max_index(index), " ",
            xs.count({it; 0}.has(index == 0 && it > 3) && index > 0), " ", index, "\n");
    };
};
