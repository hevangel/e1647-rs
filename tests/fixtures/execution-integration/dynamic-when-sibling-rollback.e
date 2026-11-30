type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !allow: bool = TRUE;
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
        keep allow or count == 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.shared = 44;
        packet.alpha'count = 12;
        packet.large'count = 13;
        packet.allow = FALSE;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
    };
};
