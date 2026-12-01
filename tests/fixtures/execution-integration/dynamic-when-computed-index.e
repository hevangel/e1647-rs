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
        out(packet.shared, " ", packet.alpha'items[0], " ", packet.large'items[1], "\n");
        packet.offset = 0;
        gen packet;
        out(packet.shared, " ", packet.alpha'items[0], " ", packet.alpha'items[1], " ", packet.large'items[1], "\n");
    };
};
