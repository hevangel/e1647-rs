type mode_t: [alpha, beta];
type size_t: [small, large];
type items_t: list of uint(bits: 3);
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    shared: uint;
    when alpha'mode {
        items: items_t;
        keep me.items[0] == shared;
        keep items[0] >= minimum;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep self.items[0] == shared + 2;
        keep items[1] == shared - 2;
        keep items.size() == 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.alpha'items[0] = 3;
        packet.large'items[0] = 4;
        packet.shared = 9;
        packet.minimum = 6;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
