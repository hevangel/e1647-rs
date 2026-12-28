<'
// T8.8 (clause 30.5.16): the predefined files struct is reachable as a
// method receiver and flush_log_file() parses with no arguments (at run
// time the call records a flush point of the captured log, LANG-15).
extend sys {
    run() is also {
        files.flush_log_file();
    };
};
'>
