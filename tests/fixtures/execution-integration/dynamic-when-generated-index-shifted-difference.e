type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !bias: uint = 2;
    offset: uint(bits: 1);
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == 2;
        keep items[1] == 2;
        keep items[(self.pick + me.offset) - (me.bias + 0)] == shared;
        keep items[me.bias - (self.pick + me.offset)] == shared;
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
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.bias, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.alpha'pick = 1;
        packet.offset = 1;
        packet.bias = 0;
        packet.alpha'items[0] = 0;
        packet.large'items[0] = 0;
        packet.shared = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.bias, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
