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
// LANG-25: a member path (field, list item, method call) takes its
// declared enumerated type and joins the check. Paths of the literal's
// own type, and a path beside an enumerand declared by both types, are
// not reported.
struct path_s {
    c: color_t;
    s: size_t;
    sizes: list of size_t;
    tone: tone_t;
    pick(): size_t is {
        result = s;
    };
    keep c in [red, s];
    keep c in [red .. me.s];
};
extend sys {
    p: path_s;
    check_paths() is {
        out(p.c in [red, p.s], "\n");
        out(p.c in [p.c, small .. large], "\n");
        out(p.c in [green, p.sizes[0]], "\n");
        out(p.c in [blue, p.pick()], "\n");
        out(p.c in [(p.s), red], "\n");
        out(p.c in [p.c, red .. cyan], "\n");
        out(p.tone in [dark, p.tone], "\n");
        out(p.tone in [p.tone, dark, bright], "\n");
    };
};
