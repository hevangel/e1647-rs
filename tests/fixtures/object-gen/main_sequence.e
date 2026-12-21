// GEN-17: the MAIN sequence started for a driver is generated, so its
// fields hold values under the sequence type's `keep` constraints
// (including those added by `extend MAIN`) when body() starts.
type kind_t: [READ, WRITE];
struct item_s {
    value: uint(bits: 3);
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    count: uint(bits: 4);
    keep count == 3;
    mode: kind_t;
    keep mode == WRITE;
    !untouched: uint;
    body() is also {
        out("count ", count, " mode ", mode, " untouched ", untouched, "\n");
    };
};
extend MAIN seq_s {
    extra: uint(bits: 4);
    keep extra in [8..9];
    keep extra != 8;
    body() is also {
        out("extra ", extra, "\n");
    };
};
extend sys {
    !driver: driver_u;
};
