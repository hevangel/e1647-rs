type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !require_offset: uint = 0;
    offset: uint(bits: 1);
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == 2;
        keep items[0] == 2;
        keep items[self.pick - me.offset] == shared;
        keep shared >= minimum;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep items[0] == shared + 2;
        keep offset >= require_offset;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.alpha'pick = 0;
        packet.offset = 1;
        packet.alpha'items[1] = 0;
        packet.large'items[0] = 0;
        packet.shared = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
