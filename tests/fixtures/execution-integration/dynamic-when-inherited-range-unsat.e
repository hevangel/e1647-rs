type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !upper_bound: uint = 10;
    ~window: uint;
    keep window in [4..12];
    when alpha'mode {
        keep window >= 6;
    };
    when large'size {
        keep window <= upper_bound;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.window rgf= 9;
        packet.upper_bound = 5;
        gen packet;
    };
    check() is also {
        out(packet.window, " ", rgf_get_range(packet.window), "\n");
    };
};
