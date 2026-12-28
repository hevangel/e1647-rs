define <arith'exp> "ARITH <name>" as computed {
    var n := (2 + 3) * 4 - 9 / 2 % 3;
    result = $1 + "_" + n.to_string() + "_" + (-0x1f).to_string();
};
define <list'exp> "PICK <num>" as computed {
    var names := {"zero"; "one"; "two"};
    if not names.is_empty() and names.size() > 2 {
        result = names[2] + $1;
    };
};
define <branch'exp> "BRANCH <name>" as computed {
    if $1 == "a" or $1 < "a" {
        return "low";
    } else if $1.size() >= 2 {
        return "long";
    } else {
        return TRUE.to_string();
    };
};
define <fallback'exp> "DECLINE <name>" as { kept };
define <declines'exp> "DECLINE <name>" as computed {
    result = $1.to_upper();
};
x = ARITH v;
x = PICK 7;
x = BRANCH a;
x = BRANCH bb;
x = BRANCH z;
x = DECLINE q;
