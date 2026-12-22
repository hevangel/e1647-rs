-- A bound set may hold at most one `out` port: two would both drive
-- the shared value (LANG-22, LANG-26: E0428 at elaboration).
unit mon_u {
    p: out simple_port of uint is instance;
    q: out simple_port of uint is instance;
    keep bind(p, q);
};
extend sys {
    m: mon_u is instance;
};
