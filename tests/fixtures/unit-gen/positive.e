// GEN-13: unit instances below sys are generated under their own
// type's constraints, top-down, together with the parent constraints
// over paths through them.
type mode_t: [IDLE, FAST, SLOW];
struct cfg_s {
    level: uint(bits: 4);
    keep level == 6;
};
unit leaf_u {
    depth: uint(bits: 4);
    keep depth in [8..9];
    keep depth != 8;
};
unit lane_u {
    width: uint;
    keep width in [2..4];
    keep width != 3;
    mode: mode_t;
    keep mode != IDLE;
    cfg: cfg_s;
    leaf: leaf_u is instance;
    !untouched: uint;
};
unit env_u {
    lane: lane_u is instance;
    id: uint(bits: 8);
    keep lane.width == 4 or id == 0;
    keep id == 12;
    keep lane.leaf.depth == 9;
    keep lane.mode == SLOW;
};
extend sys {
    env: env_u is instance;
    pair_a: lane_u is instance;
    pair_b: lane_u is instance;
    lanes: list of lane_u is instance;
    keep lanes.size() == 2;
    count: uint(bits: 4);
    keep count == 3;
    keep pair_a.width == count + 1 and count < 8;
    keep pair_b.width + pair_a.width == 6;
    keep soft pair_a.mode == FAST;
    run() is also {
        out("env id ", env.id, " width ", env.lane.width, " mode ", env.lane.mode, "\n");
        out("leaf depth ", env.lane.leaf.depth, " cfg ", env.lane.cfg.level, "\n");
        out("pair ", pair_a.width, " ", pair_b.width, " mode ", pair_a.mode, "\n");
        out("lanes ", lanes[0].width in [2, 4], " ", lanes[1].mode != IDLE, " ", lanes[1].leaf.depth, "\n");
        out("untouched ", env.lane.untouched, "\n");
    };
};
