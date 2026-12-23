define <swap'exp> "SWAP \(<exp>, <exp>\)" as {
    pair($2, $1);
};
define <elements'exp> "LIST \(<exp,...>\)" as {
    [$1];
};
define <opt'exp> "OPT <name>[ with <num>]" as {
    pick($1, $2);
};
