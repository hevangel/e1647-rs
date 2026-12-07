type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !bias: uint = 1;
    shared: uint;
    when alpha'mode {
        pick: int(bits: 2);
        items: list of uint(bits: 3);
        keep pick < 0;
        keep items.size() == 1;
        keep items[pick + bias] == shared;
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
        packet.alpha'pick = -1;
        packet.shared = 9;
        packet.alpha'items = {3; 4};
        packet.large'items = {6};
        packet.bias = 0;
        gen packet;
    };
    check() is also {
        out(packet.alpha'pick, " ", packet.shared, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
