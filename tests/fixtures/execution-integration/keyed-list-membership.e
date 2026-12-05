type codes_t: list (key: it) of uint;
struct entry_s {
    !code: uint = 4;
};
struct keyed_entry_s {
    !reference: entry_s;
};
extend sys {
    !codes: codes_t;
    !entries: list (key: it.code) of entry_s;
    !calls: uint = 0;

    lookup(values: codes_t, code: uint): bool is {
        return values.key_exists(code);
    };
    get_codes(): codes_t is {
        calls = calls + 1;
        return codes;
    };
    run() is also {
        var alias: codes_t = codes;
        out(codes.key_exists(4), "\n");
        alias.add(4);
        alias.add(4);
        out(lookup(codes, 4), " ", codes.key_exists(5), "\n");
        out(get_codes().key_exists(4), " ", calls, "\n");
        alias.add(12);
        var index: int = get_codes().key_index(12);
        out(index, " ", calls, "\n");
        alias.insert(0, 8);
        out(codes.key_index(4), " ");
        alias.delete(1);
        out(codes.key_index(4), " ");
        alias.delete(1);
        var missing: int = codes.key_index(4);
        out(missing, " ", missing == UNDEF, " ", codes.key_exists(4), "\n");
        var entry: entry_s = new entry_s;
        entries.add(entry);
        out(entries.key_exists(4), "\n");
        entry.code = 9;
        out(entries.key_exists(4), " ", entries.key_exists(9), "\n");
        var other: entry_s = new entry_s;
        out(entries.key_index(9), " ");
        entries.insert(0, other);
        out(entries.key_index(9), " ");
        other.code = 9;
        out(entries.key_index(9), " ");
        entries.delete(0);
        out(entries.key_index(9), " ");
        entry.code = 7;
        out(entries.key_index(9) == UNDEF, "\n");

        var reference: entry_s = entry;
        var separate: entry_s = new entry_s;
        separate.code = entry.code;
        var objects: list (key: it) of entry_s = {entry};
        out(objects.key_exists(reference), " ", objects.key_index(reference), "\n");
        out(objects.key_exists(separate), " ", objects.key_index(separate) == UNDEF, "\n");
        objects.insert(0, separate);
        out(objects.key_index(reference), " ");
        objects.delete(1);
        out(objects.key_exists(reference), " ", objects.key_index(reference) == UNDEF, "\n");

        var wrapper: keyed_entry_s = new keyed_entry_s;
        wrapper.reference = reference;
        var references: list (key: it.reference) of keyed_entry_s = {wrapper};
        var second: keyed_entry_s = new keyed_entry_s;
        second.reference = reference;
        references.insert(0, second);
        out(references.key_exists(entry), " ", references.key_index(entry), " ");
        second.reference = separate;
        out(references.key_index(entry), " ", references.key_index(separate), "\n");
        references.delete(0);
        out(references.key_index(entry), " ", references.key_exists(separate), " ",
            references.key_index(separate) == UNDEF, "\n");
    };
};
