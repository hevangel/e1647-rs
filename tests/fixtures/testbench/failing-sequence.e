<'
// A failing sequence body ends alone: the other sequence and the run go
// on to the post-run phases.
struct item_s { n: uint; };
sequence bad_seq using item = item_s, created_driver = bad_driver;
sequence good_seq using item = item_s, created_driver = good_driver;
extend bad_seq {
    !zero: uint;
    body() @sys.any is only { wait cycle; out(1 / zero, "\n"); };
};
extend good_seq {
    body() @sys.any is only { wait [3]*cycle; out("good done\n"); };
};
extend sys {
    bad: bad_driver is instance;
    good: good_driver is instance;
    check() is also { out("check phase\n"); };
};
'>
