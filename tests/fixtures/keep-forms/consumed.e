// GEN-07: the recorded binding and attribute keep forms are consumed
// by elaboration and the port model; the value constraints beside them
// gate generation. No diagnostic is expected.
unit lane_u {
    width: uint;
    keep width in [2..4];
    keep width != 3;
    data: in simple_port of bit is instance;
    keep data.hdl_path() == "top.data";
    mirror: in simple_port of bit is instance;
    keep bind(data, mirror);
    spare: in simple_port of bit is instance;
    keep bind(spare, empty);
    clk$: in event_port is instance;
    keep clk$.hdl_path() == "top.clk";
    keep clk$.edge() == fall;
};
extend sys {
    lane: lane_u is instance;
    keep lane.pack_options() == packing.low_big_endian;
    keep lane.per_inst_cover() == YES;
    count: uint(bits: 4);
    keep count > 10 and count < 12;
    run() is also {
        out("count ", count, "\n");
        out("data connected ", lane.data.is_connected(), "\n");
        out("spare connected ", lane.spare.is_connected(), "\n");
    };
};
