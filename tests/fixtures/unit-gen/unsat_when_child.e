// GEN-17: a `when` view's constraint over its child unit joins the
// child's own constraints; together they have no solution.
type kind_t: [A, B];
unit leaf_u {
    depth: uint(bits: 4);
    keep depth > 2;
};
unit env_u {
    kind: kind_t;
    keep kind == B;
    when B env_u {
        leaf: leaf_u is instance;
        keep leaf.depth == 1;
    };
};
extend sys {
    env: env_u is instance;
    run() is also {
        out("run\n");
    };
};
