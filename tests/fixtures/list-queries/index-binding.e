extend sys {
    run() is also {
        var xs: list of int = {10; 20; 30};
        out(xs.all_indices(it == (index + 1) * 10), "\n");
        out(xs.count(index == 1), "\n");
        var ys := xs.apply(it + index);
        out(ys, "\n");
    };
};
