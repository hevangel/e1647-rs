type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !capacity: uint = 4;
    !stride: uint = 2;
    !bias: uint = 1;
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == capacity;
        keep items[0] == 2;
        keep items[1] == 1;
        keep items[2] == 5;
        keep items[self.pick * me.stride + bias] == shared;
        keep items[me.stride * self.pick + bias] >= minimum;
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
        packet.alpha'items[0] = 3;
        packet.alpha'items[1] = 4;
        packet.alpha'items[2] = 2;
        packet.alpha'items[3] = 1;
        packet.large'items[0] = 6;
        packet.shared = 9;
        packet.stride = 3;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.stride, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
