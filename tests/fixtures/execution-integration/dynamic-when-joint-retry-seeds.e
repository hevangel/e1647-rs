// GEN-20: a whole-object retry re-runs the joint sibling solve with a
// fresh per-solve seed. The joint solve of `packet` may pick `shared` as
// 10, 11 or 12; the child unit then needs `v == shared` but only allows
// 11, so a wrong pick fails the child and regenerates the unit tree
// (GEN-13). With the fixed run seed every retry repeated the same pick
// and some seeds ended in E0407.
type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint(bits: 4);
    keep shared in [10..12];
    when alpha'mode {
        count: uint(bits: 4);
        keep count == shared;
    };
    when large'size {
        other: uint(bits: 4);
        keep other == shared + 1;
    };
};
unit child_u {
    v: uint(bits: 4);
    keep v == 11;
};
unit top_u {
    packet: packet_s;
    child: child_u is instance;
    keep child.v == packet.shared;
};
extend sys {
    top: top_u is instance;
    run() is also {
        out(top.packet.shared, " ", top.packet.alpha'count, " ", top.packet.large'other, " ", top.child.v, "\n");
    };
};
