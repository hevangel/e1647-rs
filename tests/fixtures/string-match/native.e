// Native string-match patterns (clause 4.12.2): case insensitive, the
// pattern covers the whole string, `*` spans non-white-space characters,
// `...` spans anything, and white space in the pattern spans one or more
// white-space characters.
extend sys {
    run() is also {
        var name: string = "Core_Driver";
        print name ~ "core_driver";
        print name ~ "CORE*";
        print name ~ "*_driver";
        print name ~ "*";
        print name ~ "core";
        print name !~ "*monitor";
        print "" ~ "*";
        print "" ~ "...";
        print "" ~ "";
        print "two words" ~ "*";
        print "two words" ~ "...";
        print "two words" ~ "two*";
        print "two words" ~ "two...";
        print "two words" ~ "* *";
        print "two \t  words" ~ "two words";
        print "twowords" ~ "two words";
        print "a.b" ~ "a.b";
        print "axb" ~ "a.b";
        print "a..b" ~ "a..b";
        print "a b c d" ~ "a...d";
        print "a b c d" ~ "a*d";
        print "x[1]+y?" ~ "x[1]+y?";
        print "/path" ~ "/path";
        print "/" ~ "/";
        print "unit 7 ready" ~ "unit * ready";
        print "unit 7 not ready" ~ "unit * ready";
        print "unit 7 not ready" ~ "unit ... ready";
    };
};
