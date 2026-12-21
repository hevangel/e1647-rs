<'
// EX-04: the generation sub-phase hooks belong to the generation
// boundary; a wait in post_generate() is E0425.
extend sys {
    post_generate() is also {
        out("POST BEFORE");
        wait [1] * cycle;
        out("POST AFTER");
    };
};
'>
