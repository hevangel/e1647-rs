type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    ~window: uint;
    keep window in [4..12];
    when alpha'mode {
        edge_value: uint(bits: 4);
        keep edge_value == 6;
        keep window >= edge_value;
    };
    when large'size {
        edge_value: uint(bits: 4);
        keep edge_value == 10;
        keep window <= edge_value;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.window, " ", rgf_get_range(packet.window), " ", rgf_get_range(packet.alpha'window), " ", rgf_get_range(packet.large'window), "\n");
        packet.window rgf= 9;
        gen packet;
        out(packet.window, " ", rgf_get_range(packet.window), "\n");
    };
};
