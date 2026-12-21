`timescale 1ps/1ps
// Independently authored TMP-08 trigger profile. The e side drives every
// input; the counter is the simulated value the level trigger samples.
module sim_triggers;
    reg a = 0;
    reg b = 0;
    reg en = 0;
    reg clk = 0;
    reg [7:0] count = 0;

    always @(posedge clk) count <= count + 1;
endmodule
