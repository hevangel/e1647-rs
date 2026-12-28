// GEN-21: a joint sibling problem with no solution, in a unit whose
// constraint reaches a child unit. The child-unit conjunct is deferred,
// so the joint solve runs and reports its own E0407 instead of declining.
type mode_t: [alpha, beta];
type size_t: [small, large];
unit child_u {
    v: uint(bits: 8);
};
unit top_u {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint(bits: 8);
    child: child_u is instance;
    keep child.v == shared + 1;
    when alpha'mode {
        count: uint(bits: 3);
        keep shared == count + 40;
    };
    when large'size {
        count: uint(bits: 3);
        keep shared == count + 60;
    };
};
extend sys {
    top: top_u is instance;
};
