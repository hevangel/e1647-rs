<'
// Temporal expressions in an `@clk` TCM are sampled by `clk`.
extend sys {
    event clk;
    event other;
    event a;
    event b;
    !flag: bool = FALSE;
    !level: uint = 0;
    inner() @other is {
        out("inner entry\n");
        wait cycle;
        out("inner cycle: next other\n");
    };
    t() @clk is {
        // `a` and `b` in one period of `clk` are not a sequence.
        wait {@a; @b};
        out("sequence a b\n");
        // An `a` sampled before the wait started does not count.
        wait @a;
        out("next a\n");
        wait @a @other;
        out("a on other\n");
        wait true(flag);
        out("flag\n");
        wait rise(level);
        out("rise level\n");
        wait {cycle; cycle};
        out("two cycles\n");
        compute inner();
        wait cycle;
        out("back on clk\n");
        wait detach(@a);
        out("detached a\n");
        // A negation is decided only where `clk` occurs.
        wait not {@a; @b};
        out("not a b\n");
    };
    mark(n: uint) is {
        out("mark ", n, "\n");
    };
    run() is also {
        start t();
        wait cycle;
        mark(1);
        emit clk;
        // Both operands before one `clk`: no sequence.
        wait cycle;
        mark(2);
        emit a;
        emit b;
        emit clk;
        wait cycle;
        mark(3);
        emit a;
        emit clk;
        wait cycle;
        mark(4);
        emit b;
        emit a;
        emit clk;
        // The `a` of step 4 completed nothing after the sequence matched.
        wait cycle;
        mark(5);
        emit clk;
        wait cycle;
        mark(6);
        emit a;
        emit clk;
        wait cycle;
        mark(7);
        emit a;
        emit other;
        flag = TRUE;
        wait cycle;
        mark(8);
        emit clk;
        wait cycle;
        mark(9);
        level = 1;
        wait cycle;
        mark(10);
        emit clk;
        wait cycle;
        mark(11);
        emit clk;
        wait cycle;
        mark(12);
        emit other;
        wait cycle;
        mark(13);
        emit clk;
        wait cycle;
        mark(14);
        emit other;
        wait cycle;
        mark(15);
        emit clk;
        wait cycle;
        mark(16);
        emit other;
        wait cycle;
        mark(17);
        emit clk;
        wait cycle;
        mark(18);
        emit a;
        emit clk;
        wait cycle;
        mark(19);
        wait cycle;
        mark(20);
        emit clk;
        wait cycle;
    };
};
'>
