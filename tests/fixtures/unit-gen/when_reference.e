// GEN-18: a unit reference (no `is instance`) declared in a `when`
// view has a storage slot, so the view's methods are selected and run.
// The reference holds the default unit and is never generated.
type kind_t: [A, B];
unit leaf_u {
    depth: uint(bits: 4);
    keep depth == 3;
};
unit env_u {
    kind: kind_t;
    show() is empty;
    when B env_u {
        peer: leaf_u;
        show() is only {
            out("B peer ", peer.depth, "\n");
        };
    };
    when A env_u {
        show() is only {
            out("A\n");
        };
    };
};
extend sys {
    envs: list of env_u is instance;
    keep envs.size() == 2;
    keep envs[0].kind == A;
    keep envs[1].kind == B;
    run() is also {
        for each in envs {
            it.show();
        };
    };
};
