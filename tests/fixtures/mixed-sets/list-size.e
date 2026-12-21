// LANG-24: a list-size constraint through a mixed set literal narrows
// the length domain to the literal's values, like a pure range does,
// including lengths past the default list maximum, a value list and a
// negated literal.
struct sized_s {
    a: list of uint;
    b: list of uint;
    c: list of uint;
    d: list of uint;
    keep a.size() in [1, 3 .. 5];
    keep b.size() in [7, 10 .. 12];
    keep c.size() in [2, 6];
    keep d.size() not in [0 .. 1, 3];
    keep d.size() <= 5;
};
extend sys {
    run() is also {
        var sample: sized_s;
        var bad: int = 0;
        var sa: list of uint;
        var sb: list of uint;
        var sc: list of uint;
        var sd: list of uint;
        for i from 1 to 80 {
            gen sample;
            if not (sample.a.size() in [1, 3 .. 5]) { bad += 1; };
            if not (sample.b.size() in [7, 10 .. 12]) { bad += 1; };
            if not (sample.c.size() in [2, 6]) { bad += 1; };
            if sample.d.size() in [0 .. 1, 3] or sample.d.size() > 5 { bad += 1; };
            if not sa.has(it == sample.a.size()) { sa.add(sample.a.size()); };
            if not sb.has(it == sample.b.size()) { sb.add(sample.b.size()); };
            if not sc.has(it == sample.c.size()) { sc.add(sample.c.size()); };
            if not sd.has(it == sample.d.size()) { sd.add(sample.d.size()); };
        };
        out("violations ", bad, "\n");
        out("a sizes ", sa.sort(it), "\n");
        out("b sizes ", sb.sort(it), "\n");
        out("c sizes ", sc.sort(it), "\n");
        out("d sizes ", sd.sort(it), "\n");
    };
};
