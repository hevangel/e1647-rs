define HIGH_LIMIT 6;
type narrow_t: int(bits: 8) [-3..HIGH_LIMIT];
type equal_t: int(bits: 8) [-3..3 * 2];
type wider_t: int(bits: 8) [-3..7];
type alias_t: narrow_t;
template struct range_box_t of <type> {
    update(value: <type>) is { };
};
template extend range_box_t of <type> {
    update(value: equal_t) is also { };
};
struct range_methods_s {
    static no_change(value: alias_t): narrow_t is { return value; };
    static change_range(value: equal_t): narrow_t is { return value; };
};
extend range_methods_s {
    static no_change(value: equal_t): alias_t is also { };
    static change_range(value: narrow_t): wider_t is also { };
};
extend sys {
    !good_box: range_box_t of alias_t;
    !bad_box: range_box_t of wider_t;
};
