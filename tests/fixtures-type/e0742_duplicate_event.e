<'
struct s {
    event done;
    event done;
};
struct overridden {
    event done;
};
extend overridden {
    event done is only @sys.any;
};
extend sys {
    s1: s;
    o1: overridden;
};
'>
