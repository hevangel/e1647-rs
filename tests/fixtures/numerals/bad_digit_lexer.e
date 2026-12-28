-- A digit outside the base ends the literal (4'b1, then a stray 2); it is
-- not accepted as an MVL digit.
struct packet {
    a: uint(bits: 8);
    keep a == 4'b12;
};
