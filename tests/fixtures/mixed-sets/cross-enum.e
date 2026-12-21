// LANG-24: every named value of one bracket set literal is an enumeral
// of one enumerated type. Mixing two types is reported once per
// literal, at the first value of the other type, in a mixed literal, a
// pure range, a value list and an iterated set. An enumerand declared
// by both types names neither and is not reported.
type color_t: [red, green, blue, cyan];
type size_t: [small, medium, large];
type shade_t: [dark, light, red_ish];
type tone_t: [dark, bright];
struct cross_s {
    c: color_t;
    keep c in [red, medium .. large];
    keep c in [red .. small];
    keep c in [red, small];
};
extend sys {
    run() is also {
        var c: color_t = blue;
        out(c in [green, blue .. cyan, large], "\n");
        out(light in [dark, light .. red_ish], "\n");
        for each (e) in [green, small .. large] {
            out(e, " ");
        };
    };
};
