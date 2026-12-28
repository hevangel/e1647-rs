// LANG-21: a range part needs its high bound; the missing bound is a
// parse error rather than a silently shortened set.
struct unclosed_s {
    x: uint;
    keep x in [3, 7 .. ];
};
