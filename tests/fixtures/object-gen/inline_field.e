// GEN-17: an `is inline` struct field is generated like any other
// struct field, under its type's constraints and the enclosing ones.
struct cfg_s {
    level: uint(bits: 4);
    keep level in [5..6];
    width: uint(bits: 4);
};
extend sys {
    cfg: cfg_s is inline;
    keep cfg.level != 5;
    keep cfg.width == cfg.level + 2;
    run() is also {
        out("level ", cfg.level, " width ", cfg.width, "\n");
    };
};
