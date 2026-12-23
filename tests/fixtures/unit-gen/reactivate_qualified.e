// GEN-24: the qualified-assignment release point. `env.P'sel = ...`
// stores a field declared in the view `P`. `sel` selects the nested
// view `B`, so the qualified store releases the child unit of `B` when
// `sel` becomes A, and storing B again generates the child anew
// (`!hits` is back at 0, `depth` is 6 again).
type mode_t: [P, Q];
type kind_t: [A, B];
unit leaf_u {
    !hits: uint = 0;
    depth: uint(bits: 4);
    keep depth == 6;
};
unit env_u {
    !mode: mode_t = P;
    show() is empty;
    bump() is empty;
    when P'mode {
        sel: kind_t;
        when B'sel {
            leaf: leaf_u is instance;
            bump() is only { leaf.hits += 4; };
            show() is only { out("hits ", leaf.hits, " depth ", leaf.depth, "\n"); };
        };
    };
};
extend sys {
    env: env_u is instance;
    run() is also {
        env.P'sel = B;
        env.bump();
        env.show();
        env.P'sel = A;
        env.P'sel = B;
        env.show();
    };
};
