type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint;
    when alpha'mode {
        count: uint(bits: 3);
        keep shared == count + 40;
    };
    when large'size {
        count: uint(bits: 3);
        keep shared == count + 47;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
        gen packet;
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
    };
};
