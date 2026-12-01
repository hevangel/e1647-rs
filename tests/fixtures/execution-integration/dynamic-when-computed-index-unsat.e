type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !offset: int = -1;
    !minimum: uint = 5;
    shared: uint;
    when alpha'mode {
        items: list of uint(bits: 3);
        keep items[me.offset + 1] == shared;
        keep items[me.offset + 1] >= minimum;
        keep offset == 0 => items[0] == 1;
        keep items.size() == 2;
    };
    when large'size {
        const position: uint = 0;
        items: list of uint(bits: 3);
        keep items[position + 1] == shared + 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        packet.alpha'items[0] = 3;
        packet.alpha'items[1] = 4;
        packet.large'items[0] = 2;
        packet.large'items[1] = 6;
        packet.shared = 9;
        packet.offset = 1;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
