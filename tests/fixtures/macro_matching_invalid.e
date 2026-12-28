define <unbalanced'exp> "BAD [x" as {
    1;
};
define <too_many'exp> "TOO <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp> <exp>" as {
    1;
};
define <bad_ref'exp> "REF <exp>" as {
    $2;
};
define <leading'exp> "<exp> TAIL" as {
    1;
};
define <grouped'exp> "REP (a|b)* end" as {
    1;
};
define <filed'exp> "LOAD <file>" as {
    1;
};
