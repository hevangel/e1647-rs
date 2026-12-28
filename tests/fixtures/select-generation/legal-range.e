struct legal_s {
    highest: uint(bits: 5);
    lowest: uint(bits: 5);
    edge: uint(bits: 5);
    preferred: uint(bits: 8);
    pinned: uint(bits: 4);
    // `max` of the values the field-only predicates allow: 30, not 31.
    keep highest >= 10;
    keep highest % 3 == 0;
    keep soft highest == select { 1 : max; };
    keep lowest % 4 == 1;
    keep soft lowest == select { 1 : min; };
    keep edge in [5 .. 9];
    keep edge % 2 == 0;
    keep soft edge == select { 1 : edges; };
    // A kept soft range bounds the select's range.
    keep soft preferred > 100;
    keep soft preferred == select { 1 : min; };
    // A select never displaces an ordinary soft value constraint.
    keep soft pinned == 3;
    keep soft pinned == select { 1 : max; };
};
struct related_s {
    a: uint(bits: 4);
    b: uint(bits: 4);
    keep a + b == 20;
    keep soft b == 15;
    // Unsatisfiable next to `a + b == 20`: the select is dropped before
    // the earlier-declared soft constraint on b.
    keep soft a == select { 1 : [0 .. 2]; };
};
extend sys {
    run() is also {
        var legal: legal_s;
        var related: related_s;
        gen legal;
        gen related;
        print legal.highest, legal.lowest, legal.edge == 6 or legal.edge == 8;
        print legal.preferred, legal.pinned;
        print related.a, related.b;
    };
};
