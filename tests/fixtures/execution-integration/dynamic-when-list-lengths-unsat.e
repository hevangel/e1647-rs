type mode_t: [alpha, beta];
type size_t: [small, large];
type values_t: list of uint(bits: 4);
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !limit: uint = 6;
    shared: uint;
    when alpha'mode {
        values: values_t;
        keep me.values.size() == shared;
        keep values.size() >= 5;
    };
    when large'size {
        values: list of uint(bits: 4);
        keep self.values.size() == shared + 1;
        keep values.size() <= limit;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.alpha'values[0] = 7;
        packet.large'values[0] = 11;
        packet.limit = 5;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'values.size(), " ", packet.large'values.size(), "\n");
        out(packet.alpha'values[0], " ", packet.large'values[0], "\n");
    };
};
