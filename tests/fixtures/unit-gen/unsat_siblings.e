// GEN-13: a constraint across two child units is checked once both are
// generated; no generated pair satisfies it.
unit lane_u {
    width: uint(bits: 4);
    keep width in [2..4];
};
extend sys {
    left: lane_u is instance;
    right: lane_u is instance;
    keep left.width + right.width == 12;
    run() is also {
        out("run\n");
    };
};
