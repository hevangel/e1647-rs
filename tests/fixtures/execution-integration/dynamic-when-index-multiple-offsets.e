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
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.alpha'items[1], " ", packet.large'items, "\n");
        packet.head = 4;
        packet.tail = 2;
        packet.required_pick = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'pick, " ", packet.offset, " ", packet.alpha'items[2], " ", packet.large'items, "\n");
    };
};
