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
        packet.alpha'pick = 0;
        packet.offset = 1;
        packet.alpha'items[0] = 3;
        packet.alpha'items[1] = 4;
        packet.large'items[0] = 6;
        packet.shared = 9;
        packet.bias = 3;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.bias, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
