<'
#define LIMIT 7

struct counter_s {
    kind: [SMALL, LARGE];
    when LARGE counter_s {
        import helper;
    };
    limit(): uint is {
        return LIMIT;
    };
};
'>
