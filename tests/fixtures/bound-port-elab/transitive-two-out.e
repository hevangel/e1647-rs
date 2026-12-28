-- The set is the transitive closure of the keep bind edges: p and r
-- are both `out` and joined through q (E0428 at elaboration).
unit mon_u {
    p: out simple_port of uint is instance;
    q: in simple_port of uint is instance;
    r: out simple_port of uint is instance;
    keep bind(p, q);
    keep bind(q, r);
};
extend sys {
    m: mon_u is instance;
};
