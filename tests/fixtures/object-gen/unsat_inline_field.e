// GEN-17: an enclosing constraint on an `is inline` struct field that
// contradicts the field type's own constraints reports E0407.
struct cfg_s {
    level: uint(bits: 4);
    keep level in [5..6];
};
extend sys {
    cfg: cfg_s is inline;
    keep cfg.level == 9;
    run() is also {
        out("run\n");
    };
};
