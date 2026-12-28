// GEN-17: a child unit declared only in a `when` subtype is created
// with the view's slot and generated under its own type's constraints
// and the view's constraints over it (read in the view's frame, so the
// view's own fields resolve there).
type kind_t: [A, B];
unit leaf_u {
    depth: uint(bits: 4);
    keep depth > 2;
};
unit env_u {
    kind: kind_t;
    show() is empty;
    when B env_u {
        leaf: leaf_u is instance;
        x: uint(bits: 4);
        keep x in [4..5];
        keep x != 5;
        keep leaf.depth == x + 7;
        show() is only {
            out("B depth ", leaf.depth, " x ", x, "\n");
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
