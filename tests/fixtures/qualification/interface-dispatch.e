<'
type count_t: int;
interface compute_i { twice(x: count_t): count_t; };
struct base_s {
    twice(value: int): int is { return value * 2; };
};
struct child_s like base_s implementing compute_i { };
extend sys {
    run() is also {
        var target: child_s = new child_s;
        var handle: compute_i = target;
        out("E1647_RESULT twice=", handle.twice(7), "\n");
        out("E1647_DONE interface-dispatch\n");
    };
};
'>