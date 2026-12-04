type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        !items: list of uint(bits: 3) = {2; 5};
        keep items[self.pick] == shared;
        keep shared >= minimum;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep items[0] == shared + 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.alpha'items[0] = 5;
        packet.alpha'items[1] = 2;
        packet.large'items[0] = 0;
        packet.shared = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
