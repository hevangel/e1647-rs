define TOP 7;
type compact_t: uint(bits: 4) [1..TOP];
type octet_t: uint(bits: 8);
type equivalent_t: uint(bits: 4) [1..3 + 4];
type alias_t: equivalent_t;
type narrower_t: uint(bits: 4) [1..6];
type all_byte_t: byte [0..255];
interface ranged_i {
    equivalent(value: compact_t): compact_t;
    full_byte(value: all_byte_t);
    smaller(value: list of compact_t);
    larger(): compact_t;
};
struct ranged_s implementing ranged_i {
    equivalent(value: alias_t): equivalent_t is { return value; };
    full_byte(value: octet_t) is { };
    smaller(value: list of narrower_t) is { };
    larger(): uint(bits: 4) is { return 2; };
};
