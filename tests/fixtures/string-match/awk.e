// AWK-style string-match patterns (clause 4.12.3): `/.../` delimits a
// case-sensitive regular expression that may match any substring.
extend sys {
    run() is also {
        var msg: string = "status: ERR code=42";
        print msg ~ "/ERR/";
        print msg ~ "/err/";
        print msg ~ "/^status/";
        print msg ~ "/^ERR/";
        print msg ~ "/=42$/";
        print msg ~ "/code=[0-9]+$/";
        print msg ~ "/code=[0-9]{3}/";
        print msg ~ "/code=[[:digit:]]{2}$/";
        print msg !~ "/WARN|FATAL/";
        print msg ~ "/(WARN|ERR) code/";
        print "aaab" ~ "/^a*b$/";
        print "b" ~ "/^a*b$/";
        print "b" ~ "/^a+b$/";
        print "color" ~ "/^colou?r$/";
        print "colour" ~ "/^colou?r$/";
        print "colouur" ~ "/^colou?r$/";
        print "abab" ~ "/^(ab){2}$/";
        print "ababab" ~ "/^(ab){2}$/";
        print "ababab" ~ "/^(ab){2,}$/";
        print "abababab" ~ "/^(ab){1,3}$/";
        print "x1" ~ "/^[a-z][0-9]$/";
        print "X1" ~ "/^[a-z][0-9]$/";
        print "Q" ~ "/^[^a-z]$/";
        print "-" ~ "/^[a-]$/";
        print "]" ~ "/^[]a]$/";
        print "a.c" ~ "/^a\\.c$/";
        print "abc" ~ "/^a\\.c$/";
        print "abc" ~ "/^a.c$/";
        print "a/b" ~ "/a\\/b/";
        print "tab\there" ~ "/b\\th/";
        print "anything" ~ "//";
        print "" ~ "/^$/";
        print "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!" ~ "/^(a*)*$/";
    };
};
