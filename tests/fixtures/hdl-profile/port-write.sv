`timescale 1ps/1ps
// Independently authored bridge profile for integer writes (HDL-03).
module port_write;
    reg signed [31:0] word;
    reg [63:0] wide;
    reg [39:0] offset;
    initial begin
        word = 0;
        wide = 0;
        offset = 0;
    end
endmodule
