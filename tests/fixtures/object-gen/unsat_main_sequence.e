// GEN-17: contradictory `keep` constraints on the started MAIN sequence
// report E0407, and its body() does not start.
struct item_s {
    value: uint(bits: 3);
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    count: uint(bits: 4);
    keep count > 9;
    keep count < 5;
    body() is also {
        out("body ", count, "\n");
    };
};
extend sys {
    !driver: driver_u;
    run() is also {
        out("run\n");
    };
};
