type mode_t: [alpha, beta];
type size_t: [small, large];
struct packet_s {
    !mode: mode_t = alpha;
    !size: size_t = large;
    shared: uint;
    when alpha'mode {
        count: uint(bits: 3);
        ~window: uint(bits: 3);
        keep shared == count + 40;
        keep window >= count + 1;
        ~spare: uint(bits: 2);
        keep spare in [1..3];
    };
    when large'size {
        count: uint(bits: 3);
        ~window: uint(bits: 3);
        keep shared == count + 44;
        keep window <= count;
        keep window >= 2;
    };
};
extend sys {
    packet: packet_s;
    run() is also {
        out(packet.shared, " ", packet.alpha'count, " ", packet.large'count, "\n");
        out(rgf_get_range(packet.alpha'window), " ", rgf_get_range(packet.large'window), "\n");
        out(rgf_get_range(packet.alpha'spare), " ", packet.alpha'spare, "\n");
        gen packet;
        out(packet.shared, " ", rgf_get_range(packet.alpha'window), " ", rgf_get_range(packet.large'window), "\n");
    };
};
