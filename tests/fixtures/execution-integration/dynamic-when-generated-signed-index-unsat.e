type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !minimum: uint = 5;
    !maximum_pick: int = 1;
    shared: uint;
    when alpha'mode {
        pick: int(bits: 2);
        items: list of uint(bits: 3);
        keep items[0] == 1;
        keep pick <= maximum_pick;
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
        packet.alpha'pick = -2;
        packet.alpha'items[0] = 3;
        packet.alpha'items[1] = 4;
        packet.large'items[0] = 6;
        packet.shared = 9;
        packet.maximum_pick = -1;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
