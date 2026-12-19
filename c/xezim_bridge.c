/*
 * xezim_bridge.c — VPI control bridge for mixed e + SystemVerilog
 * testcases.
 *
 * The simulator (xezim) is the master: after elaboration this module
 * first negotiates a per-session reply tag on stdin, then enters a control
 * loop that reads one command per line from stdin and answers exactly one
 * framed response line per command on stdout:
 *
 *   SESSION <tag>           -> E1647/1 <tag> READY
 *   SET <path> <value>      -> E1647/1 <tag> OK
 *   GET <path>              -> E1647/1 <tag> VAL <value>
 *   RUN <delay>             -> E1647/1 <tag> OK, then
 *                              E1647/1 <tag> READY at the target tick's
 *                              writable post-NBA checkpoint
 *   FINISH                  -> E1647/1 <tag> BYE
 *
 * Any other response is `E1647/1 <tag> ERR <reason>`. The tag is a random
 * per-session value supplied by the Rust caller over stdin, so ordinary
 * design output (including text that looks like an old untagged READY / OK
 * / VAL / ERR / BYE reply) cannot be mistaken for a bridge response. The
 * negotiated tag is not a secret from a design that deliberately reads the
 * simulator's stdin; designs are expected to use stdout for output.
 *
 * Built by the Dockerfile:
 *   cc -shared -fPIC -I<xezim>/include -o bridge.so xezim_bridge.c
 */

#include <errno.h>
#include <inttypes.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "vpi_user.h"

#define BRIDGE_FRAME_PROTOCOL "E1647/1"
#define BRIDGE_TOKEN_CAPACITY 64

static char session_token[BRIDGE_TOKEN_CAPACITY + 1];

static void control_loop(void);

/* Bridge output is framed with the tag negotiated on stdin. Design output
 * can share stdout without entering the bridge's reply namespace. */
static void bridge_reply(const char *payload)
{
    printf("\n%s %s %s\n", BRIDGE_FRAME_PROTOCOL, session_token, payload);
    fflush(stdout);
}

static void bridge_replyf(const char *format, ...)
{
    char payload[1024];
    va_list args;
    va_start(args, format);
    vsnprintf(payload, sizeof payload, format, args);
    va_end(args);
    bridge_reply(payload);
}

/* The vpiIntVal transfer is explicitly limited to at most 32 signal bits. */
static int supported_signal(vpiHandle handle)
{
    PLI_INT32 width = vpi_get(vpiSize, handle);
    if (width < 1 || width > 32) {
        bridge_reply("ERR signal width must be from 1 to 32 bits");
        return 0;
    }
    return 1;
}

static int parse_delay(const char *text, uint64_t *delay)
{
    char *end;
    unsigned long long value;
    if (*text < '0' || *text > '9') return 0;
    errno = 0;
    value = strtoull(text, &end, 10);
    if (errno || *end != '\0' || value > UINT64_MAX) return 0;
    *delay = (uint64_t)value;
    return 1;
}

static int valid_session_token(const char *token)
{
    size_t length = strlen(token);
    size_t i;
    if (length < 1 || length > BRIDGE_TOKEN_CAPACITY) return 0;
    for (i = 0; i < length; ++i) {
        char c = token[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
              (c >= '0' && c <= '9'))) {
            return 0;
        }
    }
    return 1;
}

/* Read the first command and establish the reply namespace before any
 * regular response is emitted. Failure leaves the simulator without a
 * session rather than falling back to an ambiguous untagged protocol. */
static int session_handshake(void)
{
    char line[1024];
    char candidate[BRIDGE_TOKEN_CAPACITY + 1], extra;
    if (fgets(line, sizeof line, stdin) == NULL) return 0;
    if (strchr(line, '\n') == NULL && !feof(stdin)) {
        int c;
        while ((c = getchar()) != '\n' && c != EOF) { }
        return 0;
    }
    line[strcspn(line, "\r\n")] = '\0';
    if (sscanf(line, "SESSION %64s %c", candidate, &extra) != 1 ||
        !valid_session_token(candidate)) {
        return 0;
    }
    strcpy(session_token, candidate);
    bridge_reply("READY");
    return 1;
}

/* Resume after the simulator has processed active and nonblocking updates
 * for this step. The callback must also allow the driver's next SET. */
static PLI_INT32 reenter_cb(p_cb_data cb_data)
{
    (void)cb_data;
    bridge_reply("READY");
    control_loop();
    return 0;
}

static void control_loop(void)
{
    char line[1024];

    while (fgets(line, sizeof line, stdin)) {
        if (strchr(line, '\n') == NULL && !feof(stdin)) {
            int c;
            while ((c = getchar()) != '\n' && c != EOF) { }
            bridge_reply("ERR command exceeds input buffer");
            continue;
        }
        line[strcspn(line, "\r\n")] = '\0';

        if (strncmp(line, "SET ", 4) == 0) {
            char path[512];
            char number[64], extra, *end;
            long long value;
            vpiHandle handle;
            s_vpi_value value_data;
            if (sscanf(line + 4, "%511s %63s %c", path, number, &extra) != 2) {
                bridge_reply("ERR usage: SET <path> <value>");
                continue;
            }
            errno = 0;
            value = strtoll(number, &end, 10);
            if (errno || *end != '\0' || value < INT32_MIN || value > INT32_MAX) {
                bridge_reply("ERR SET requires a signed 32-bit integer");
                continue;
            }
            handle = vpi_handle_by_name(path, NULL);
            if (handle == NULL) {
                bridge_replyf("ERR no such signal '%s'", path);
                continue;
            }
            if (!supported_signal(handle)) {
                vpi_release_handle(handle);
                continue;
            }
            value_data.format = vpiIntVal;
            value_data.value.integer = (PLI_INT32)value;
            vpi_put_value(handle, &value_data, NULL, vpiNoDelay);
            vpi_release_handle(handle);
            bridge_reply("OK");
        } else if (strncmp(line, "GET ", 4) == 0) {
            char path[512], extra;
            vpiHandle handle;
            s_vpi_value value_data;
            if (sscanf(line + 4, "%511s %c", path, &extra) != 1) {
                bridge_reply("ERR usage: GET <path>");
                continue;
            }
            handle = vpi_handle_by_name(path, NULL);
            if (handle == NULL) {
                bridge_replyf("ERR no such signal '%s'", path);
                continue;
            }
            if (!supported_signal(handle)) {
                vpi_release_handle(handle);
                continue;
            }
            value_data.format = vpiBinStrVal;
            vpi_get_value(handle, &value_data);
            if (value_data.value.str == NULL ||
                strspn(value_data.value.str, "01") != strlen(value_data.value.str)) {
                vpi_release_handle(handle);
                bridge_reply("ERR GET does not support X/Z signal values");
                continue;
            }
            value_data.format = vpiIntVal;
            vpi_get_value(handle, &value_data);
            vpi_release_handle(handle);
            bridge_replyf("VAL %d", value_data.value.integer);
        } else if (strncmp(line, "RUN ", 4) == 0) {
            s_cb_data callback_data;
            s_vpi_time delay_time;
            uint64_t delay;
            if (!parse_delay(line + 4, &delay)) {
                bridge_reply("ERR RUN requires an unsigned 64-bit delay");
                continue;
            }
            delay_time.type = vpiSimTime;
            delay_time.high = (PLI_UINT32)(delay >> 32);
            delay_time.low = (PLI_UINT32)delay;
            memset(&callback_data, 0, sizeof callback_data);
            callback_data.reason = cbReadWriteSynch;
            callback_data.cb_rtn = reenter_cb;
            callback_data.time = &delay_time;
            callback_data.index = 0;
            callback_data.user_data = NULL;
            if (vpi_register_cb(&callback_data) == NULL) {
                bridge_reply("ERR could not register the time callback");
                continue;
            }
            bridge_reply("OK");
            return; /* the callback re-enters the loop */
        } else if (strcmp(line, "FINISH") == 0) {
            bridge_reply("BYE");
            vpi_control(vpiFinish);
            return;
        } else if (line[0] == '\0') {
            /* ignore empty input lines */
        } else {
            bridge_reply("ERR unknown command");
        }
    }
    /* stdin closed without FINISH: end the simulation. */
    vpi_control(vpiFinish);
}

static PLI_INT32 end_of_compile_cb(p_cb_data cb_data)
{
    (void)cb_data;
    if (!session_handshake()) {
        fprintf(stderr, "xezim bridge: expected a valid SESSION handshake\n");
        vpi_control(vpiFinish);
        return 0;
    }
    control_loop();
    return 0;
}

static void register_bridge(void)
{
    s_cb_data callback_data;
    memset(&callback_data, 0, sizeof callback_data);
    callback_data.reason = cbEndOfCompile;
    callback_data.cb_rtn = end_of_compile_cb;
    callback_data.index = 0;
    callback_data.user_data = NULL;
    vpi_register_cb(&callback_data);
}

void (*vlog_startup_routines[])(void) = {
    register_bridge,
    0
};
