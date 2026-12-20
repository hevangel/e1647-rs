type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint(bits: 3);
    when alpha'mode {
        count: uint(bits: 3);
        keep count == 4;
        keep shared == count * 1073741825;
    };
    when large'size {
        other: uint(bits: 3);
        keep other == 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        gen packet;
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'other, "\n");
    };
};
