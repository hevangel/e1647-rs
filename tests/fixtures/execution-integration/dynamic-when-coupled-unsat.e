type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !offset: uint = 47;
    shared: uint;
    when alpha'mode {
        count: uint(bits: 3);
        keep shared == count + 40;
    };
    when large'size {
        count: uint(bits: 3);
        keep shared == count + offset;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.offset = 60;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
    };
};
