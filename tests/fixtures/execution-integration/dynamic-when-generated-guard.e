type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    read_items: bool;
    !goal: uint = 5;
    keep soft read_items == TRUE;
    !capacity: uint = 0;
    !required_pick: uint = 1;
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep pick == required_pick;
        keep items.size() == capacity;
        keep read_items => items[pick] == shared;
        keep not read_items || items[pick] == shared;
        keep read_items ? items[pick] == shared : shared == 5;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep items[0] == shared + 1;
        keep shared == goal;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.read_items, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.goal = 6;
        packet.capacity = 1;
        packet.required_pick = 0;
        gen packet;
        out(packet.shared, " ", packet.read_items, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.goal = 5;
        gen packet;
        out(packet.shared, " ", packet.read_items, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
