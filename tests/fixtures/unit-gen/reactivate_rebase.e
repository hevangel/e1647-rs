// GEN-24: a view that becomes active again regenerates its child unit
// under the parent's constraints over it too, rebased onto the child
// (`keep leaf.depth == limit`: `limit` is the parent's generated value,
// here 11), not only under the child's own constraints.
type kind_t: [A, B];
unit leaf_u {
    depth: uint(bits: 4);
    keep depth > 2;
};
unit env_u {
    kind: kind_t;
    limit: uint(bits: 4);
    keep limit == 11;
    show() is empty;
    when B env_u {
        leaf: leaf_u is instance;
        keep leaf.depth == limit;
        show() is only {
            out("depth ", leaf.depth, "\n");
        };
    };
};
extend sys {
    env: env_u is instance;
    keep env.kind == B;
    run() is also {
        env.show();
        env.kind = A;
        env.kind = B;
        env.show();
    };
};
