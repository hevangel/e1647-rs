<'
-- QUAL-07 generation summary: soft constraints compatible with the hard
-- constraints fix a value; a soft constraint that contradicts them is
-- dropped. The markers count samples with each implied property.
struct kept_s {
    value: uint(bits: 4);
    keep value < 10;
    keep soft value == 7;
};
struct dropped_s {
    value: uint(bits: 4);
    keep value < 8;
    keep soft value == 12;
};
struct ranged_s {
    value: uint(bits: 4);
    keep value > 2;
    keep soft value in [1 .. 3];
};
struct later_s {
    value: uint(bits: 4);
    keep soft value == 3;
};
extend later_s {
    keep soft value == 5;
};
extend sys {
    run() is also {
        var samples: uint = 0;
        var soft_kept: uint = 0;
        var hard_over_soft: uint = 0;
        var soft_range_narrowed: uint = 0;
        var later_soft_wins: uint = 0;
        for i from 1 to 20 {
            var kept: kept_s;
            var dropped: dropped_s;
            var ranged: ranged_s;
            var later: later_s;
            gen kept;
            gen dropped;
            gen ranged;
            gen later;
            samples += 1;
            if kept.value == 7 { soft_kept += 1; };
            if dropped.value < 8 { hard_over_soft += 1; };
            if ranged.value == 3 { soft_range_narrowed += 1; };
            if later.value == 5 { later_soft_wins += 1; };
        };
        out("E1647_RESULT samples=", samples, "\n");
        out("E1647_RESULT soft_kept=", soft_kept, "\n");
        out("E1647_RESULT hard_over_soft=", hard_over_soft, "\n");
        out("E1647_RESULT soft_range_narrowed=", soft_range_narrowed, "\n");
        out("E1647_RESULT later_soft_wins=", later_soft_wins, "\n");
        out("E1647_DONE generation-soft-summary\n");
    };
};
'>
