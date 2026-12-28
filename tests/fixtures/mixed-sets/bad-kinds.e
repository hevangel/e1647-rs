// LANG-21: a mixed set literal is typed part by part, so a non-scalar
// range bound or a mismatched single value is still reported.
struct kinds_s {
    x: uint;
    keep x in [3, "low" .. 9];
    keep x in [1 .. 2, "three"];
};
