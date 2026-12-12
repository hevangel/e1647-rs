type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !head: uint = 2;
    !tail: uint = 1;
    !required_pick: uint = 1;
    offset: uint(bits: 1);
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep items.size() == 3;
        keep items[0] == 2;
        keep pick == required_pick;
        keep items[self.pick + (me.head - (me.offset + me.tail))] == shared;
        keep items[(me.offset + me.head) - (self.pick + me.tail)] == shared;
        keep shared >= 5;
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
        packet.alpha'items[2] = 6;
        packet.large'items[0] = 6;
        packet.shared = 9;
        packet.head = 5;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.head, " ", packet.tail, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
