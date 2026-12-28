<'
// EX-04: a clause 33 blocking call in a check failure action stays
// E0421, and the message names the atomic boundary.
extend sys {
    s: semaphore;
    run() is also {
        s = new semaphore;
        check that 1 == 2 else {
            s.down();
        };
    };
};
'>
