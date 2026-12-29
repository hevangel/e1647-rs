// TS-11: a qualified member the named type does not declare (E0307).
type color_t: [red, green];
struct s { !x: uint; };
extend sys {
    run() is also {
        var a: uint = s::missing;
        var b: color_t = red;
    };
};
