// GEN-07: attribute and binding keep forms that nothing records report
// E0424 at their own position instead of silently dropping out of
// generation. The value constraints still gate gen.
unit lane_u {
    data: in simple_port of bit is instance;
    keep data.delayed() == FALSE;
    keep data.edge() == rise;
    keep bind(data, external);
};
struct item_s {
    size: uint(bits: 8);
    keep size < 4 and me.hdl_path() == "x";
};
extend sys {
    lane: lane_u is instance;
    keep lane.hdl_path() == "top.lane";
    mode: uint(bits: 4);
    keep mode == 3 or lane.hdl_path() == "top.alt";
    run() is also {
        var item: item_s;
        gen item;
        out("small ", item.size < 4, "\n");
    };
};
