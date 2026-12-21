// String-match captures (clause 4.12): a successful `~` sets `$0` to the
// whole matched text and `$1`..`$N` to the native wildcards (`*`, `...`)
// or the AWK-style parenthesized groups, left to right. This reading is
// the implementation's own (see `src/string_match.rs`).
extend sys {
    show() is {
        out("$0=", $0, " $1=", $1, " $2=", $2, " $3=", $3, "\n");
    };

    run() is also {
        // Before any successful match every capture is empty.
        show();
        // Native: each wildcard is a capture, in the original case.
        var name: string = "Core_Driver";
        print name ~ "core*";
        show();
        print "unit 7 not ready" ~ "unit * ... ready";
        show();
        print "Unit 7 Ready" ~ "unit * ready";
        show();
        // A failed match leaves the previous captures in place.
        print "unit 7" ~ "unit * ready";
        show();
        // `...` spans white space; greedy-first: `$1` takes the most.
        print "xaya" ~ "...a...";
        show();
        // A pattern without wildcards: `$0` only, and the higher
        // captures of the earlier match are cleared.
        print "hello" ~ "HELLO";
        show();
        // AWK-style: `$0` is the matched substring, groups by opening
        // parenthesis.
        var msg: string = "status: ERR code=42";
        print msg ~ "/(ERR|WARN) code=([0-9]+)/";
        show();
        print "2024-05" ~ "/^(([0-9]+)-([0-9]+))$/";
        show();
        // Leftmost, then longest.
        print "xabcabcab" ~ "/(abc)+/";
        show();
        // A group that does not take part captures the empty string.
        print "b" ~ "/(a)|b/";
        show();
        // A repeated group captures its last iteration.
        print "abab" ~ "/^(a|b){4}$/";
        show();
        // `!~` is FALSE on a successful match, and that match still sets
        // the captures.
        print "id=9" !~ "/id=(.)/";
        show();
        // Captures read as ordinary strings.
        var count: string = $1;
        print count == "9";
        if "key: value" ~ "*: *" then {
            print append($2, "/", $1);
        };
        // A capture past the last group reads as "".
        print $7 == "";
    };
};
