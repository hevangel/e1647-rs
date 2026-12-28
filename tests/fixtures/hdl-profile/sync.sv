`timescale 1ps/1ps
// Independently authored HDL-02 profile: a free-running clock the e side
// never drives. Posedges fall on odd ticks, so none coincides with a
// two-tick cycle boundary.
module sync_profile;
    reg clk = 0;
    reg en = 0;
    reg [7:0] count = 0;

    always #1 clk = ~clk;
    always @(posedge clk) if (en) count <= count + 1;
endmodule
