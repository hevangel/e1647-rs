// GEN-21: the joint sibling solve of a unit whose constraints reach a
// child unit. Only the joint solve finds `shared` 47 (alpha count 7,
// large count 0). The conjuncts over `child.` paths are left out of the
// joint problem, rebased onto the child unit (GEN-13) and checked after
// it is generated. Before GEN-21 they made the joint solve decline and
// the per-view fallback reported E0407.
type mode_t: [alpha, beta];
type size_t: [small, large];
unit child_u {
    v: uint(bits: 8);
    w: uint(bits: 8);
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
        keep shared == count + 47 and child.w == count + 50;
    };
};
extend sys {
    top: top_u is instance;
    run() is also {
        out(top.shared, " ", top.alpha'count, " ", top.large'count, " ", top.child.v, " ", top.child.w, "\n");
    };
};
