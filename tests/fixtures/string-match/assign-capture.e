// The string-match captures (clause 4.12) are set only by a successful
// match; assigning one is a run-time error.
extend sys {
    run() is also {
        print "ab" ~ "a*";
        print $1;
        $1 = "z";
        print $1;
    };
};
