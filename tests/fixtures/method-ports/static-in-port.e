-- An in method port needs an implementing method p$ whose parameters
-- and result match its method_type; an out port has no implementation.
method_type m_t(x: int): int;
unit no_impl_u {
    p: in method_port of m_t is instance;
};
unit arity_u {
    p: in method_port of m_t is instance;
    p$(x: int, y: int): int is { result = x; };
};
unit type_u {
    p: in method_port of m_t is instance;
    p$(x: string): int is { result = 0; };
};
unit result_u {
    p: in method_port of m_t is instance;
    p$(x: int) is { };
};
unit out_u {
    p: out method_port of m_t is instance;
    p$(x: int): int is { result = x; };
};
unit good_u {
    p: in method_port of m_t is instance;
    p$(x: int): int is { result = x; };
};
