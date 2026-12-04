type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !shift: uint = 1;
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == 3;
        keep items[0] == 2;
        keep items[1] == 1;
        keep items[self.pick] < 3;
        keep items[(me.shift + 0) + self.pick] == shared;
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
        packet.shift = 2;
        gen packet;
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
