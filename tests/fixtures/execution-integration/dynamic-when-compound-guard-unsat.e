define ENABLE_READS TRUE;
type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !read_items: bool = FALSE;
    !offset: uint = 0;
    !capacity: uint = 0;
    !required_pick: uint = 1;
    shared: uint;
    when alpha'mode {
        pick: uint(bits: 1);
        items: list of uint(bits: 3);
        keep pick == required_pick;
        keep items.size() == capacity;
        keep (ENABLE_READS && read_items && (offset + 1 == 2)) => items[pick] == shared;
        keep (not read_items || offset == 0) || items[pick] == shared;
        keep (FALSE && items[pick] != shared) || shared >= 5;
        keep (read_items && offset == 1) ? items[pick] == shared : shared >= 5;
    };
    when large'size {
        items: list of uint(bits: 3);
        keep items[0] == shared + 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
        packet.alpha'items = {3; 4};
        packet.large'items = {6};
        packet.shared = 9;
        packet.alpha'pick = 1;
        packet.read_items = TRUE;
        packet.offset = 1;
        gen packet;
    };
    check() is also {
        out(packet.shared, " ", packet.alpha'pick, " ", packet.alpha'items, " ", packet.large'items, "\n");
    };
};
