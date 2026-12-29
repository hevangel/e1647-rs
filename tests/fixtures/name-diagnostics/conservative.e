// TS-11: what cannot be proven stays unreported: a member of a subtype, a
// local that may not be bound and predefined names this stage lacks.
struct s {
    wide: bool;
    when wide'wide {
        extra: uint;
        more(): uint is { return extra; };
    };
    read(c: bool) is {
        if c { var maybe: uint = 1; };
        print maybe;
        print extra;
        var a: uint = more();
        var b: uint = min(1, 2);
        var d: s = new with { print wide; };
    };
};
