type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint;
    when alpha'mode {
        count: uint;
        keep shared >= 37;
        keep count == shared;
    };
    when large'size {
        count: uint;
        keep shared <= 37;
        keep count == shared + 1;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
        packet.shared = 5;
        gen packet;
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
    };
};
