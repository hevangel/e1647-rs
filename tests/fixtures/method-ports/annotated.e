-- A method_type declaration accepts annotation attachments (35.3). The
-- annotation type is declared in another module, so none is declared here.
@note(text = "adder")
method_type add_t(a: int, b: int): int;
@note(text = "sink")
@other
method_type sink_t(msg: string);

unit server {
    srv_add: in method_port of add_t is instance;
    srv_add$(a: int, b: int): int is { result = a + b; };
};
