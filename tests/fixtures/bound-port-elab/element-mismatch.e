-- Ports of one bound set must have the same element type (LANG-22,
-- LANG-26: E0429 at elaboration); `uint` and `uint(bits: 8)` differ.
unit mon_u {
    p: in simple_port of uint is instance;
    q: out simple_port of uint(bits: 8) is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
};
