-- A named numeric type takes a known vector through numeric_from_int.
struct counted_s implementing numeric_i of (counted_s, TRUE, 32) {
    !raw: int;
    set_initial_value() is { raw = 0; };
    numeric_assign(other: counted_s) is { raw = other.raw; };
    numeric_from_int(n: int) is { raw = n; };
    numeric_compare(other: counted_s): int is {
        if raw == other.raw { return 0; };
        return -1;
    };
    numeric_to_string(radix: numeric_format_kind): string is {
        return append(raw);
    };
};
numeric_type counted_t: counted_s;
extend sys {
    run() is also {
        var a: counted_t = 4'bh0h;
        out(a, "\n");
        var b: counted_t = 4'b1x01;
        out("not reached\n");
    };
};
