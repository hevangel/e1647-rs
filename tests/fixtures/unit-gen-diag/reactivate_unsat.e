// GEN-24: a failed generation during reactivation. The parent's
// `keep leaf.depth == limit` is rebased onto the reactivated child
// with the parent's current `limit` (here 1), which contradicts the
// child's own `keep depth > 2`. The assignment that reactivates the
// view reports E0407 and the run stops at that statement; the child
// keeps the value of its last rejected candidate (implementation
// decision, as for a failed child during `gen_unit_tree`).
type kind_t: [A, B];
unit leaf_u {
    depth: uint(bits: 4);
    keep depth > 2;
};
unit env_u {
    kind: kind_t;
    limit: uint(bits: 4);
    keep limit == 11;
    when B env_u {
        leaf: leaf_u is instance;
        keep leaf.depth == limit;
        show() is only { out("depth ", leaf.depth, "\n"); };
    };
    show() is empty;
};
extend sys {
    env: env_u is instance;
    keep env.kind == B;
    run() is also {
        env.show();
        env.kind = A;
        env.limit = 1;
        env.kind = B;
        out("unreached\n");
    };
};
