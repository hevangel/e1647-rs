type mode_t: [alpha, beta];
type size_t: [small, large];
type flag_t: bool;
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    !enabled: bool = TRUE;
    shared: bool;
    count: uint(bits: 6);
    when alpha'mode {
        choice: flag_t;
        keep choice == shared;
        keep choice => count == 37;
    };
    when large'size {
        choice: bool;
        keep choice != shared;
        keep enabled && not choice;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'choice, " ", packet.large'choice, " ", packet.count, "\n");
        gen packet;
        out(packet.shared, " ", packet.alpha'choice, " ", packet.large'choice, " ", packet.count, "\n");
    };
};
