`timescale 1ps/1ps
// Independently authored HDL-09 profile: one signal past the bridge's
// 256-bit limit and one narrow signal.
module wider_profile;
    reg [299:0] huge_bus = 0;
    reg [7:0] narrow = 42;
endmodule
