// GEN-13: a child unit's own constraints gate the implicit generation;
// a contradiction in them is an E0407, not an ungenerated child.
unit lane_u {
    width: uint(bits: 4);
    keep width > 9;
    keep width < 5;
};
extend sys {
    lane: lane_u is instance;
    run() is also {
        out("run\n");
    };
};
