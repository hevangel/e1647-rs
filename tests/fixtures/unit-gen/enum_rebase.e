// GEN-17: an enumerated parent value rebased onto a child unit enters
// as its enumerand, so the child is generated under it. Without the
// literal the constraint is only checked after the child is generated,
// and 32 tree attempts rarely draw the one matching value of 60.
type mode_t: [V0, V1, V2, V3, V4, V5, V6, V7, V8, V9, V10, V11, V12, V13, V14, V15, V16, V17, V18, V19, V20, V21, V22, V23, V24, V25, V26, V27, V28, V29, V30, V31, V32, V33, V34, V35, V36, V37, V38, V39, V40, V41, V42, V43, V44, V45, V46, V47, V48, V49, V50, V51, V52, V53, V54, V55, V56, V57, V58, V59];
unit lane_u {
    mode: mode_t;
    keep mode != V59;
};
unit env_u {
    m: mode_t;
    keep m in [V40..V58];
    lane: lane_u is instance;
    keep lane.mode == m;
};
extend sys {
    env: env_u is instance;
    run() is also {
        out(env.m == env.lane.mode, " ", env.lane.mode in [V40..V58], "\n");
    };
};
