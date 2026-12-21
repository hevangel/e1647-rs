type color_t: [RED, GREEN, BLUE];
define ANSWER 6 * 7;
struct choices_s {
    single: uint(bits: 8);
    listed: uint(bits: 8);
    remaining: uint(bits: 4);
    flag: bool;
    color: color_t;
    other_color: color_t;
    passed: uint(bits: 4);
    nested: uint(bits: 8);
    overridden: uint(bits: 8);
    // A single value, named constants included.
    keep soft single == select { 10 : ANSWER; };
    // A range list of values and inclusive ranges.
    keep soft listed == select { 1 : [3, 7 .. 9]; };
    // `others`: inside the range and not named by a value arm.
    keep soft remaining == select { 0 : [1 .. 13]; 1 : others; };
    // Zero-weight arms are never drawn.
    keep soft flag == select { 0 : TRUE; 5 : FALSE; };
    keep soft color == select { 1 : BLUE; };
    // Rejected draws are redrawn on the next attempt.
    keep other_color != RED;
    keep soft other_color == select { 1 : [RED, GREEN]; };
    // `pass` in the later select defers to the earlier one.
    keep passed in [2 .. 3];
    keep soft passed == select { 1 : max; };
    keep soft passed == select { 1 : pass; };
    // The later select draws first; the earlier one refines within it.
    keep soft nested == select { 1 : [10 .. 20]; };
    keep soft nested == select { 1 : [15 .. 30]; };
    // An earlier select with no value in the later arm is dropped.
    keep soft overridden == select { 1 : [0 .. 5]; };
    keep soft overridden == select { 1 : [100 .. 102]; };
};
extend sys {
    run() is also {
        var c: choices_s;
        gen c;
        print c.single, c.listed == 3 or c.listed in [7 .. 9], c.remaining, c.flag;
        print c.color, c.other_color, c.passed;
        print c.nested in [15 .. 20], c.overridden in [100 .. 102];
    };
};
