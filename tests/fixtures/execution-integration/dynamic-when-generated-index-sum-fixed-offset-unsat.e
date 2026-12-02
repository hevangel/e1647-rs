type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !bias: uint = 1;
    offset: uint(bits: 1);
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == 4;
        keep items[bias] == 2;
        keep items[bias + 1] == 1;
        keep items[(self.pick + me.offset) + bias] == shared;
        keep items[self.pick + (bias + me.offset)] >= minimum;
        keep shared >= minimum;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep items[0] == shared + offset + 1;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.alpha'pick = 0;
        packet.offset = 0;
        packet.alpha'items[0] = 3;
        packet.alpha'items[1] = 4;
        packet.alpha'items[2] = 2;
        packet.alpha'items[3] = 7;
        packet.large'items[0] = 6;
        packet.shared = 9;
        packet.bias = 2;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
