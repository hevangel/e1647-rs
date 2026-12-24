// GEN-24: the `chosen_from` release point. `gen env.kind` with `keep
// kind chosen_from read_only(pool)` picks the list element that
// decides the view. A pick that leaves view B releases its child unit
// and a later pick that returns to B generates the child anew
// (`!hits` is back at 0, `depth` is 3).
type kind_t: [A, B];
unit leaf_u {
    !hits: uint = 0;
    depth: uint(bits: 4);
    keep depth == 3;
};
unit env_u {
    kind: kind_t;
    !pool: list of kind_t = {B};
    keep kind chosen_from read_only(pool);
    show() is empty;
    bump() is empty;
    when B env_u {
        leaf: leaf_u is instance;
        bump() is only { leaf.hits += 5; };
        show() is only { out("hits ", leaf.hits, " depth ", leaf.depth, "\n"); };
    };
};
extend sys {
    env: env_u is instance;
    run() is also {
        env.pool = {B};
        gen env.kind;
        env.bump();
        env.show();
        env.pool = {A};
        gen env.kind;
        env.pool = {B};
        gen env.kind;
        env.show();
    };
};
