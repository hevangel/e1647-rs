type colour_t: [red_v, blue_v];
extend sys {
    run() is also {
        var domain := set_of_values(bool).union(set_of_values(colour_t));
        var size: uint = domain.size();
        var smallest: int = domain.min();
        var includes: bool = blue_v in domain;
        var rendered: string = domain.to_string();
        check that size == 2;
        check that smallest == 0;
        check that includes;
        out(rendered, "\n");
    };
};
