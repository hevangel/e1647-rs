// GEN-15: the keeps of `when` views nested inside active siblings join the
// joint sibling solve. `shared` must be 9: `large` caps it at 9 while the
// nested `fancy` and `deep` views require `extra + 2 == shared` with
// `extra >= 7`. Without the nested keeps the joint solve picks `shared`
// from the siblings alone, and the nested views then reject it.
type mode_t: [alpha, beta];
type size_t: [small, large];
type kind_t: [plain, fancy];
type depth_t: [shallow, deep];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !kind: kind_t = fancy;
    !depth: depth_t = deep;
    shared: uint(bits: 4);
    when alpha'mode {
        count: uint(bits: 4);
        keep count == shared;
        when fancy'kind {
            extra: uint(bits: 4);
            keep extra + 2 == shared;
            when deep'depth {
                keep extra >= 7;
            };
        };
    };
    when large'size {
        other: uint(bits: 4);
        keep other == shared + 1;
        keep shared <= 9;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.fancy'extra, " ", packet.large'other, "\n");
        packet.shared = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'count, " ", packet.fancy'extra, " ", packet.large'other, "\n");
    };
};
