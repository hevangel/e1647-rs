// TS-11: static members have no instance, instance members need one.
struct base_s {
    static !count: uint;
    static tally(): uint is { return 1; };
};
struct s like base_s {
    !x: uint;
    size(): uint is { return x; };
    static bad(): uint is { x = 1; return size(); };
};
extend sys {
    p: s;
    run() is also {
        p.count = 1;
        var a: uint = p.tally();
        var b: uint = p.count;
    };
};
