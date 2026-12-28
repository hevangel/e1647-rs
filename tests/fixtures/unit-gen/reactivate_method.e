// GEN-23: a view can change from inside a method of the unit (an
// assignment to `kind` through the implicit receiver). The inactive view
// releases its child, and the view becoming active again generates the
// child anew under its own constraints.
type kind_t: [A, B];
unit leaf_u {
    !hits: uint = 0;
    depth: uint(bits: 4);
    keep depth == 9;
};
unit env_u {
    kind: kind_t;
    set_kind(k: kind_t) is {
        kind = k;
    };
    when B env_u {
        leaf: leaf_u is instance;
        show() is {
            leaf.hits += 1;
            out("hits ", leaf.hits, " depth ", leaf.depth, "\n");
        };
    };
    show() is empty;
};
extend sys {
    env: env_u is instance;
    keep env.kind == B;
    run() is also {
        env.show();
        env.set_kind(A);
        env.set_kind(B);
        env.show();
    };
};
