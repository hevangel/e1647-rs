// GEN-19: the started MAIN sequence's pre_generate() runs before its
// fields are generated and post_generate() after, both before body().
// A struct generated under the sequence gets both hooks too.
struct item_s {
    value: uint(bits: 3);
};
struct cfg_s {
    width: uint(bits: 4);
    keep width == 5;
    post_generate() is also {
        out("cfg post_generate width ", width, "\n");
    };
};
sequence seq_s using item = item_s, created_driver = driver_u;
extend seq_s {
    count: uint(bits: 4);
    keep count == 3;
    cfg: cfg_s;
    pre_generate() is also {
        out("seq pre_generate count ", count, "\n");
    };
    post_generate() is also {
        out("seq post_generate count ", count, "\n");
    };
    body() is also {
        out("body count ", count, "\n");
    };
};
extend MAIN seq_s {
    post_generate() is also {
        out("MAIN post_generate\n");
    };
};
extend sys {
    !driver: driver_u;
};
