extend sys {
    run() is also {
        var a := '';
        var b := 'top..sig';
        var c := 'top.sig.';
        var d := 'top.sig[]';
        var e := 'top.sig[3';
        var f := 'top.\';
        var g := 'top. sig';
        var h := 'top.sig[3]junk';
    };
};
