// LANG-21: `keep` constraints over mixed value/range set literals. Each
// generated value is checked against the literal it was constrained by;
// the distinct values seen show the generator reaches every part.
type color_t: [red, green, blue, cyan];
struct mixed_s {
    x: uint(bits: 8);
    y: int(bits: 8);
    z: uint(bits: 4);
    c: color_t;
    keep x in [3, 7 .. 9];
    keep y in [-3 .. -2, 5, 10 .. 11];
    keep z not in [0 .. 12, 14];
    keep c in [red, blue .. cyan];
};
struct joint_s {
    a: uint(bits: 4);
    b: uint(bits: 4);
    keep a in [1, 5 .. 6];
    keep b == a + 1;
};
extend sys {
    run() is also {
        var sample: mixed_s;
        var pair: joint_s;
        var bad: int = 0;
        var xs: list of uint;
        var zs: list of uint;
        for i from 1 to 60 {
            gen sample;
            gen pair;
            if not (sample.x in [3, 7 .. 9]) { bad += 1; };
            if not (sample.y in [-3 .. -2, 5, 10 .. 11]) { bad += 1; };
            if sample.z in [0 .. 12, 14] { bad += 1; };
            if sample.c == green { bad += 1; };
            if not (pair.a in [1, 5 .. 6]) or pair.b != pair.a + 1 { bad += 1; };
            if not xs.has(it == sample.x) { xs.add(sample.x); };
            if not zs.has(it == sample.z) { zs.add(sample.z); };
        };
        out("violations ", bad, "\n");
        out("x values ", xs.sort(it), "\n");
        out("z values ", zs.sort(it), "\n");
    };
};
