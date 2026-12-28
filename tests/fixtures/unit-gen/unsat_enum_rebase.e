// GEN-17: the rebased enumerand meets the child's own constraint, which
// excludes it.
type mode_t: [IDLE, FAST, SLOW];
unit lane_u {
    mode: mode_t;
    keep mode != SLOW;
};
unit env_u {
    m: mode_t;
    keep m == SLOW;
    lane: lane_u is instance;
    keep lane.mode == m;
};
extend sys {
    env: env_u is instance;
    run() is also {
        out("run\n");
    };
};
