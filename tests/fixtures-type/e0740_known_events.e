<'
struct base {
    event inherited;
    kind: [A, B];
    when A base {
        event viewed;
    };
    t() @viewed is {
        wait @inherited;
    };
};
struct derived like base {
    u() @me.inherited is {
        emit viewed;
    };
};
extend sys {
    d: derived;
    event go is @sys.any;
    on go { out("go"); };
    t() @any is {
        wait @d.inherited;
        wait @sys.go;
        var other: base = d;
        sync @other.viewed;
    };
};
'>
