extend sys {
    event pulse;
    expect eventually rise("text");
    run() is also {
        var domain: set = [1..3];
        var bad_bound: set = [1..2.5];
        var bad_reflect := set_of_values(string);
        var wrong_value := 1.5 in domain;
        var invalid_argument := domain.union(5);
        var missing_argument := domain.diff();
        var wrong_result: string = domain.intersect(domain).size();
        var wrong_val: int = domain.min_is_uint();
        wait [TRUE];
        wait true("text");
        sync ~["text"]*@pulse;
    };
};
