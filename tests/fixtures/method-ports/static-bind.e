-- keep bind() joins simple or event ports; method ports connect through
-- connect() (LANG-27).
method_type m_t(x: int): int;
unit u {
    a: out method_port of m_t is instance;
    b: in method_port of m_t is instance;
    b$(x: int): int is { result = x; };
    keep bind(a, b);
};
