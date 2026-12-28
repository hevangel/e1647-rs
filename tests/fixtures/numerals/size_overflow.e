-- A sized literal with more significant digits than its size is rejected
-- before the program runs (E0504); a zero size is E0500.
struct packet {
    a: uint(bits: 8);
    keep a == 4'hFF;
    keep a == 0'b1;
    keep a == 8'd256;
};
