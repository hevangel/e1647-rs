// GEN-15: selecting the nested `deep` view makes the joint sibling problem
// unsatisfiable (`extra >= 8` needs `shared >= 10`, `large` caps it at 9).
// The joint solve reports E0407 and the previous values stay in place.
type mode_t: [alpha, beta];
type size_t: [small, large];
type kind_t: [plain, fancy];
type depth_t: [shallow, deep];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !kind: kind_t = fancy;
    !depth: depth_t = shallow;
    shared: uint(bits: 4);
    when alpha'mode {
        count: uint(bits: 4);
        keep count == shared;
        when fancy'kind {
            extra: uint(bits: 4);
            keep extra + 2 == shared;
            when deep'depth {
                keep extra >= 8;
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
        packet.depth = deep;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.fancy'extra, " ", packet.large'other, "\n");
    };
};
