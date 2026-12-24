-- An unsized literal wider than 127 bits does not fit an integer.
struct packet {
    a: uint(bits: 8);
    keep a == 'hFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF;
};
