// LANG-21: bracket set literals that mix single values and inclusive
// ranges, outside `select`, in membership tests, set values, `for each`
// and `in_table` rows.
type color_t: [red, green, blue, cyan];
extend sys {
    run() is also {
        out(5 in [3, 7 .. 9], " ", 8 in [3, 7 .. 9], " ", 3 in [3, 7 .. 9], "\n");
        out(3 in [1 .. 2, 3], " ", 0 in [1 .. 2, 3], "\n");
        out(12 in [1, 2, 4 .. 5, 9, 11 .. 12], " ", 10 in [1, 2, 4 .. 5, 9, 11 .. 12], "\n");
        out(6 not in [3, 7 .. 9], " ", 7 not in [3, 7 .. 9], "\n");
        var k: int = 4;
        out(k in [k - 1, k + 2 .. k + 3], " ", k + 2 in [k - 1, k + 2 .. k + 3], "\n");
        var c: color_t = blue;
        out(c in [red, blue .. cyan], " ", green in [red, blue .. cyan], "\n");
        var l: list of int = {3; 8; 9};
        out(l in [3, 7 .. 9], " ", {3; 4} in [3, 7 .. 9], "\n");
        for each (v) in [1, 4 .. 6, 9] {
            out(v, " ");
        };
        out("\n");
        for each (e) in [green, blue .. cyan] {
            out(e, " ");
        };
        out("\n");
        var row_hit: bool = (2, 8) in_table { [3, 7 .. 9], 0; [1 .. 2, 5], [3, 7 .. 9]; };
        var row_miss: bool = (4, 8) in_table { [3, 7 .. 9], 0; [1 .. 2, 5], [3, 7 .. 9]; };
        out(row_hit, " ", row_miss, "\n");
    };
};
