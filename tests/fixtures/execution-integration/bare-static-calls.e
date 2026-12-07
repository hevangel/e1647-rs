struct base_s {
    static !count: uint = 1;
    static add(n: uint): uint is { count = count + n; return count; };
};
struct derived_s like base_s {
    static call_add(n: uint): uint is { return add(n); };
};
extend derived_s {
    static call_add(n) is also { result = result + 10; };
};
extend sys {
    run() is also {
        out(derived_s::call_add(2), " ", base_s::count, "\n");
    };
};
