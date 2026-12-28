// GEN-13: a parent constraint over a child-unit path joins the child's
// own constraints; the two together have no solution.
unit lane_u {
    width: uint(bits: 4);
    keep width in [2..4];
};
extend sys {
    lane: lane_u is instance;
    keep lane.width == 7;
    run() is also {
        out("run\n");
    };
};
