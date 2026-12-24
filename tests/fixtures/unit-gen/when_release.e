// GEN-18: when a view stops being active, the child unit in its slot is
// released; reactivating the view creates the child anew (the `!hits`
// counter is back at its initial value) and, after generation (GEN-23),
// generates it under its own constraints (`depth` is 5 again).
type kind_t: [A, B];
unit leaf_u {
    !hits: uint = 0;
    depth: uint(bits: 4);
    keep depth == 5;
};
unit env_u {
    kind: kind_t;
    bump() is empty;
    show() is empty;
    when B env_u {
        leaf: leaf_u is instance;
        bump() is only {
            leaf.hits = 7;
        };
        show() is only {
            out("hits ", leaf.hits, " depth ", leaf.depth, "\n");
        };
    };
};
extend sys {
    env: env_u is instance;
    keep env.kind == B;
    run() is also {
        env.bump();
        env.show();
        env.kind = A;
        env.kind = B;
        env.show();
    };
};
