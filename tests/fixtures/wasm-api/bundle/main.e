<'
// Entry file of the browser bundle fixture (WEB-01). `lib` is imported
// at file level; `lib` imports `helper` from inside a when member, and
// `helper` is imported again here (loaded once).
import lib, helper;

extend sys {
    run() is also {
        var c: counter_s = new;
        out("limit ", c.limit(), " helper ", helper_value(), "\n");
    };
};
'>
