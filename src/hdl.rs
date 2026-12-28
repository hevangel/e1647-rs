//! The simulator seam for mixed e + HDL testcases: one [`Simulator`]
//! trait, a small explicit backend registry, and the signal sources the
//! interpreter reads from.
//!
//! Two backends are registered:
//!
//! - [`XezimSimulator`] (native targets only) — the binding this crate
//!   started with: it spawns `xezim`, the external SystemVerilog
//!   simulator, with the VPI control bridge (`c/xezim_bridge.c`, see the
//!   compose `mixed` service) and drives it over stdin/stdout with a
//!   one-response-per-command line protocol. The session first negotiates a
//!   random reply tag over stdin; every bridge response is then framed as
//!   `E1647/1 <tag> <payload>`:
//!
//!   ```text
//!   SESSION <tag>        -> E1647/1 <tag> READY
//!   SET <path> <value>   -> E1647/1 <tag> OK
//!   GET <path>           -> E1647/1 <tag> VAL <value>
//!   RUN <delay>          -> E1647/1 <tag> OK, E1647/1 <tag> READY
//!   FINISH               -> E1647/1 <tag> BYE
//!   ```
//!
//!   Design output shares stdout, so ordinary untagged log lines — including
//!   text that looks exactly like an old reserved reply — are ignored.
//!   Startup and complete commands have bounded deadlines. See
//!   `docs/HDL_QUALIFICATION.md` for the concrete profile and limits.
//!
//! - [`NullSimulator`] — the no-op backend for where no simulator
//!   exists. Every operation reports the honest "no simulator" error
//!   (the interpreter surfaces backend errors as `E0408`), and "loading"
//!   it fails up front, so an `hdl_load` resolved to it never pretends
//!   to succeed. Under `target_arch = "wasm32"` a wasm sandbox has no
//!   child processes, so the xezim backend is not compiled at all and
//!   the null backend is the only registered one. It is also the tests'
//!   double for the trait dispatch.
//!
//! A third backend (VHPI, say) plugs in beside them: implement
//! [`Simulator`], give it a registry name, and add one constructor arm
//! to [`load_backend`] — the interpreter and the signal sources do not
//! change. The two-argument `hdl_load` uses [`load`]. An optional third
//! argument selects a registered backend through [`load_backend`].
//!
//! Values can also come from an injected per-cycle history
//! ([`SignalSource::Injected`]) without any backend: the interpreter's
//! virtual cycles are the sampled timeline there. Tests and offline runs
//! use that seam because the `xezim` binary is only provided inside the
//! container.
//!
//! Security posture (the spawning backend): the spawned program is the
//! fixed name `xezim` resolved through `PATH` (the container provides
//! it); every argument (bridge module, design file, top name) is
//! validated against a strict character allowlist before the argv-list
//! spawn — there is no shell and no string concatenation into a command
//! line.

use crate::numeral::{IntegerRead, MvlVector};
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::hash::{BuildHasher, Hasher};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::process::{Child, ChildStdin, Command, Stdio};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// One HDL simulator backend: how a loaded session drives signal reads
/// and writes, advances time and ends the run.
///
/// [`Simulator::load`] constructs the session — backends that need a
/// process spawn it there — and the object methods run against the
/// loaded session, which is why `load` is sized-only while the rest
/// dispatch through `dyn Simulator`.
pub trait Simulator {
    /// Load the design: construct the session for `design_file` with
    /// top module `top`, ready for commands. Fails honestly when the
    /// backend has nothing to load.
    fn load(design_file: &str, top: &str) -> Result<Self, String>
    where
        Self: Sized;

    /// The backend's registry name — the value of the backend's `NAME`
    /// const (the key [`load_backend`] matches on).
    fn name(&self) -> &'static str;

    /// Assign an integer value to a signal.
    fn set(&mut self, path: &str, value: i64) -> Result<(), String>;

    /// Write an integer to a signal of any width (HDL-03): the write behind
    /// simple ports and `'path'` expressions. The default takes what
    /// [`Simulator::set`] takes.
    fn set_integer(&mut self, path: &str, value: i128) -> Result<(), String> {
        let value = i64::try_from(value)
            .map_err(|_| format!("the '{}' backend cannot write {value}", self.name()))?;
        self.set(path, value)
    }

    /// Read an integer value from a signal.
    fn get(&mut self, path: &str) -> Result<i128, String>;

    /// Read a signal for an e port (HDL-03): an integer when the signal is
    /// at most 32 bits wide with only known bits, otherwise a vector. The
    /// default reads an integer only, which is every backend that does not
    /// carry vectors.
    fn get_value(&mut self, path: &str) -> Result<PortValue, String> {
        self.get(path).map(PortValue::Int)
    }

    /// Write a packed vector, bit for bit (HDL-03). The default refuses:
    /// a backend opts in by overriding it.
    fn set_vector(&mut self, _path: &str, _value: &MvlVector) -> Result<(), String> {
        Err(format!(
            "the '{}' backend carries integers only; it cannot write a vector",
            self.name()
        ))
    }

    /// Advance simulation time by the design's time units.
    fn run(&mut self, delay: u64) -> Result<(), String>;

    /// End the simulation and report any failed handshake/exit. A backend with
    /// nothing to end returns `Ok(())`.
    ///
    /// This is the only shutdown entry point: there is deliberately no
    /// error-ignoring `finish()` for callers to invoke accidentally. The
    /// interpreter surfaces an `Err` from `hdl_finish` as `E0408`.
    fn finish_checked(&mut self) -> Result<(), String>;
}

#[cfg(not(target_arch = "wasm32"))]
/// Validate a path or identifier passed as a simulator argument: letters,
/// digits and `/_ . -` only, non-empty, and no leading `-` (no option
/// confusion).
fn valid_location(value: &str, what: &str) -> Result<(), String> {
    let ok = !value.is_empty()
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '.' | '-'));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "invalid {what} '{value}': allowed are letters, digits and / _ . -"
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
const MAX_RESPONSE_LINE: usize = 16 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
#[cfg(not(target_arch = "wasm32"))]
const BRIDGE_FRAME_PROTOCOL: &str = "E1647/1";
#[cfg(not(target_arch = "wasm32"))]
const SESSION_TOKEN_BYTES: usize = 16;
#[cfg(not(target_arch = "wasm32"))]
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(0);

// Unix signal constants and entry points used for process-group ownership.
// Declared directly to keep the runtime dependency surface unchanged.
#[cfg(all(not(target_arch = "wasm32"), unix))]
const SIGKILL: i32 = 9;
#[cfg(all(not(target_arch = "wasm32"), unix))]
const ESRCH: i32 = 3;
#[cfg(all(not(target_arch = "wasm32"), unix))]
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

#[cfg(not(target_arch = "wasm32"))]
pub struct HdlSession {
    child: Child,
    stdin: Option<ChildStdin>,
    responses: Option<Receiver<Result<String, String>>>,
    token: String,
    timeout: Duration,
    failed: Option<String>,
    finished: bool,
    /// Vector transport limit negotiated lazily by `CAPS` (HDL-03):
    /// `None` until asked, `Some(None)` for a bridge without vectors.
    vector_limit: Option<Option<usize>>,
}

#[cfg(not(target_arch = "wasm32"))]
fn session_timeout(setting: Option<&str>) -> Result<Duration, String> {
    let millis = match setting {
        None => 30_000,
        Some(text) => text
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=300_000).contains(n))
            .ok_or("E1647_XEZIM_TIMEOUT_MS must be an integer from 1 to 300000")?,
    };
    Ok(Duration::from_millis(millis))
}

#[cfg(not(target_arch = "wasm32"))]
fn wave_enabled(setting: Option<&str>) -> Result<bool, String> {
    match setting {
        None | Some("0") => Ok(false),
        Some("1") => Ok(true),
        _ => Err("E1647_XEZIM_WAVE must be 0 or 1".to_owned()),
    }
}

/// A per-session bridge reply tag. This is framing, not a cryptographic
/// authenticator: it is sent over the simulator's stdin, so ordinary design
/// output cannot guess it, but a design deliberately reading stdin could.
#[cfg(not(target_arch = "wasm32"))]
fn new_session_token() -> String {
    let sequence = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut first = std::collections::hash_map::RandomState::new().build_hasher();
    first.write_u128(now);
    first.write_u64(u64::from(std::process::id()));
    first.write_u64(sequence);
    let first_value = first.finish();
    let mut second = std::collections::hash_map::RandomState::new().build_hasher();
    second.write_u64(first_value);
    second.write_u64(sequence.rotate_left(32));
    let token = format!("{first_value:016x}{:016x}", second.finish());
    debug_assert_eq!(token.len(), SESSION_TOKEN_BYTES * 2);
    token
}

#[cfg(not(target_arch = "wasm32"))]
fn valid_signal_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.len() > 511 || !path.bytes().all(|c| c.is_ascii_graphic()) {
        Err(
            "invalid signal path: expected 1..511 printable ASCII bytes without whitespace"
                .to_owned(),
        )
    } else {
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn configure_owned_process_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // A fresh process group per session makes the child the group
        // leader, so cleanup can signal the whole owned simulator tree
        // without ever targeting the caller's group.
        command.process_group(0);
    }
    #[cfg(not(unix))]
    {
        // Non-Unix targets retain the safe direct-child fallback below.
        let _ = command;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn signal_owned_process_group(pid: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        let Ok(pid) = i32::try_from(pid) else {
            return Ok(());
        };
        if pid <= 0 {
            return Ok(());
        }
        // The child was placed in a process group whose id is its pid.
        // Negative pid addresses only that group, never our own group.
        let result = unsafe { kill(-pid, SIGKILL) };
        if result == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ESRCH) {
            Ok(())
        } else {
            Err(format!(
                "could not kill the simulator process group: {error}"
            ))
        }
    }
    #[cfg(not(unix))]
    {
        // No portable descendant-tree operation is available; terminate()
        // still kills and reaps the direct child exactly as before.
        let _ = pid;
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl HdlSession {
    /// Load the native xezim VPI session. A complete startup/command handshake
    /// has a 30-second deadline, configurable with E1647_XEZIM_TIMEOUT_MS
    /// (1..300000). Source and bridge paths use an argv list without a shell.
    pub fn load(design_file: &str, top: &str) -> Result<Self, String> {
        let bridge = std::env::var("E1647_XEZIM_BRIDGE")
            .unwrap_or_else(|_| "/opt/xezim/bridge.so".to_owned());
        valid_location(&bridge, "VPI bridge (E1647_XEZIM_BRIDGE)")?;
        valid_location(design_file, "design file")?;
        valid_location(top, "top module name")?;
        let setting =
            std::env::var("E1647_XEZIM_TIMEOUT_MS")
                .map(Some)
                .or_else(|error| match error {
                    std::env::VarError::NotPresent => Ok(None),
                    _ => Err("E1647_XEZIM_TIMEOUT_MS is not valid Unicode".to_owned()),
                })?;
        let timeout = session_timeout(setting.as_deref())?;
        let wave = std::env::var("E1647_XEZIM_WAVE")
            .map(Some)
            .or_else(|error| match error {
                std::env::VarError::NotPresent => Ok(None),
                _ => Err("E1647_XEZIM_WAVE is not valid Unicode".to_owned()),
            })?;
        let mut command = Command::new("xezim");
        command.args(["--simulate", "--vpi-lib", &bridge, "-s", top, design_file]);
        if wave_enabled(wave.as_deref())? {
            command.arg("--wave");
        }
        Self::spawn(command, timeout)
    }

    fn spawn(mut command: Command, timeout: Duration) -> Result<Self, String> {
        let token = new_session_token();
        configure_owned_process_group(&mut command);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| {
                format!("could not spawn the simulator (is xezim on PATH?): {error}")
            })?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let mut session = Self {
            child,
            stdin,
            responses: None,
            token,
            timeout,
            failed: None,
            finished: false,
            vector_limit: None,
        };
        let Some(stdout) = stdout else {
            return Err("no stdout for the simulator".to_owned());
        };
        if session.stdin.is_none() {
            return Err("no stdin for the simulator".to_owned());
        }
        // A bounded queue prevents an eager simulator from retaining unbounded
        // log output. Dropping the receiver releases a blocked sender; the
        // session's process-group cleanup closes the owned tree's output.
        let (sender, receiver) = mpsc::sync_channel(8);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut bytes = Vec::new();
                let result = match reader
                    .by_ref()
                    .take((MAX_RESPONSE_LINE + 1) as u64)
                    .read_until(b'\n', &mut bytes)
                {
                    Ok(0) => Err("the simulator closed its output before answering".to_owned()),
                    Ok(_) if bytes.len() > MAX_RESPONSE_LINE => {
                        Err("simulator output line exceeds 16384 bytes".to_owned())
                    }
                    Ok(_) => String::from_utf8(bytes)
                        .map(|line| line.trim_end_matches(['\r', '\n']).to_owned())
                        .map_err(|_| "simulator output is not UTF-8".to_owned()),
                    Err(error) => Err(format!("could not read from the simulator: {error}")),
                };
                let terminal = result.is_err();
                if sender.send(result).is_err() || terminal {
                    break;
                }
            }
        });
        session.responses = Some(receiver);
        let deadline = Instant::now() + timeout;
        let handshake = format!("SESSION {}", session.token);
        let result = session
            .send(&handshake)
            .and_then(|()| session.expect(&["READY"], deadline, &mut 0).map(|_| ()));
        session.complete_exchange(result)?;
        Ok(session)
    }

    fn available(&self) -> Result<(), String> {
        if let Some(error) = &self.failed {
            Err(format!("simulator session is closed after: {error}"))
        } else if self.finished {
            Err("simulator session is finished".to_owned())
        } else {
            Ok(())
        }
    }

    fn terminate(&mut self) {
        self.stdin.take();
        self.responses.take();
        // Best-effort cleanup for Drop and error paths. `finish_checked`
        // calls the same group operation directly when it needs to report
        // a cleanup failure.
        let _ = signal_owned_process_group(self.child.id());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn complete_exchange<T>(&mut self, result: Result<T, String>) -> Result<T, String> {
        if let Err(error) = &result {
            self.failed = Some(error.clone());
            self.terminate();
        }
        result
    }

    fn send(&mut self, command: &str) -> Result<(), String> {
        self.available()?;
        self.stdin
            .as_mut()
            .ok_or("simulator input is closed")?
            .write_all(format!("{command}\n").as_bytes())
            .and_then(|_| self.stdin.as_mut().unwrap().flush())
            .map_err(|error| format!("could not write to the simulator: {error}"))
    }

    fn expect(
        &self,
        expected: &[&str],
        deadline: Instant,
        bytes: &mut usize,
    ) -> Result<String, String> {
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or("timed out waiting for the simulator response")?;
            let line = self
                .responses
                .as_ref()
                .ok_or("simulator output is closed")?
                .recv_timeout(remaining)
                .map_err(|error| match error {
                    mpsc::RecvTimeoutError::Timeout => {
                        "timed out waiting for the simulator response"
                    }
                    mpsc::RecvTimeoutError::Disconnected => "simulator output reader stopped",
                })??;
            *bytes += line.len() + 1;
            if *bytes > MAX_RESPONSE_BYTES {
                return Err("simulator response exceeds 1048576 bytes".to_owned());
            }
            // Only frames carrying this session's negotiated tag are bridge
            // replies. Untagged reserved-looking text is design output and
            // is deliberately ignored.
            let Some(payload) = self.framed_payload(&line)? else {
                continue;
            };
            let token = payload.split_once(' ').map_or(payload, |(token, _)| token);
            if !matches!(
                token,
                "READY" | "OK" | "VAL" | "ERR" | "BYE" | "CAPS" | "VECT"
            ) {
                return Err(format!("malformed simulator response '{payload}'"));
            }
            if token == "ERR" {
                return Err(payload.to_owned());
            }
            if !expected.contains(&token)
                || (matches!(token, "READY" | "OK" | "BYE") && payload != token)
            {
                return Err(format!(
                    "unexpected simulator response '{payload}', expected {}",
                    expected.join(" or ")
                ));
            }
            return Ok(payload.to_owned());
        }
    }

    /// Extract a bridge reply payload only when the frame carries this
    /// session's negotiated tag. A frame with our tag but no payload is a
    /// malformed bridge response, not design output.
    fn framed_payload<'a>(&self, line: &'a str) -> Result<Option<&'a str>, String> {
        let mut parts = line.splitn(3, ' ');
        if parts.next() != Some(BRIDGE_FRAME_PROTOCOL) {
            return Ok(None);
        }
        if parts.next() != Some(self.token.as_str()) {
            return Ok(None);
        }
        match parts.next() {
            Some(payload) if !payload.is_empty() => Ok(Some(payload)),
            _ => Err(format!("malformed simulator bridge frame '{line}'")),
        }
    }

    /// Assign a signed 32-bit VPI integer. Wider transfers are not supported.
    pub fn set(&mut self, path: &str, value: i64) -> Result<(), String> {
        self.available()?;
        valid_signal_path(path)?;
        i32::try_from(value).map_err(|_| SET_RANGE_ERROR)?;
        let deadline = Instant::now() + self.timeout;
        let result = (|| {
            self.send(&format!("SET {path} {value}"))?;
            self.expect(&["OK"], deadline, &mut 0).map(|_| ())
        })();
        self.complete_exchange(result)
    }

    /// Write an integer to a signal of any width (HDL-03). With vector
    /// transport the signal's width is read first (`GETV`): a signal of at
    /// most 32 bits takes a signed 32-bit value with `SET` as before; a
    /// wider signal, or a value above `0x7fff_ffff` on a 32-bit signal, is
    /// written with `SETV`, sign- or zero-extended to the signal's width.
    /// A value that does not fit is rejected before anything is written.
    /// An integers-only bridge takes `SET` alone.
    pub fn set_integer(&mut self, path: &str, value: i128) -> Result<(), String> {
        self.available()?;
        valid_signal_path(path)?;
        let narrow = i32::try_from(value).ok();
        if self.vector_capability()?.is_none() {
            let value = narrow.ok_or_else(|| {
                format!(
                    "the simulator bridge carries integers only (signed 32-bit SET) and \
                     cannot write {value} to '{path}'"
                )
            })?;
            return self.set(path, i64::from(value));
        }
        let width = self.get_vector(path)?.width();
        let bits = integer_bits(value, width)?;
        match narrow {
            Some(value) if width <= 32 => self.set(path, i64::from(value)),
            _ => self.set_vector(path, &bits),
        }
    }

    /// Read a signed 32-bit VPI integer; the bridge rejects wider/MVL signals.
    pub fn get(&mut self, path: &str) -> Result<i128, String> {
        self.available()?;
        valid_signal_path(path)?;
        let deadline = Instant::now() + self.timeout;
        let result = (|| {
            self.send(&format!("GET {path}"))?;
            let line = self.expect(&["VAL"], deadline, &mut 0)?;
            let text = line
                .strip_prefix("VAL ")
                .ok_or("malformed simulator value response")?;
            text.parse::<i32>()
                .map(i128::from)
                .map_err(|_| format!("unreadable signed 32-bit value '{text}'"))
        })();
        self.complete_exchange(result)
    }

    /// The vector transport limit the bridge advertises (HDL-03), asked
    /// once with `CAPS` and cached. A bridge that predates vector
    /// transport answers `ERR unknown command` to it; that one reply is
    /// the "integers only" answer and leaves the session usable. Any
    /// other failure ends the session like every other exchange.
    fn vector_capability(&mut self) -> Result<Option<usize>, String> {
        if let Some(limit) = self.vector_limit {
            return Ok(limit);
        }
        self.available()?;
        let deadline = Instant::now() + self.timeout;
        let result = (|| {
            self.send("CAPS")?;
            self.expect(&["CAPS"], deadline, &mut 0)
        })();
        let limit = match result {
            Ok(payload) => {
                let advertised = payload
                    .split_whitespace()
                    .find_map(|field| field.strip_prefix("vector="))
                    .map(|text| {
                        text.parse::<usize>()
                            .map_err(|_| format!("malformed capability reply '{payload}'"))
                    })
                    .transpose();
                self.complete_exchange(advertised)?
                    .map(|width| width.min(MAX_VECTOR_WIDTH))
                    .filter(|width| *width > 0)
            }
            Err(error) if error == "ERR unknown command" => None,
            Err(error) => return self.complete_exchange(Err(error)),
        };
        self.vector_limit = Some(limit);
        Ok(limit)
    }

    /// The vector limit, or the error for a bridge without vector support.
    fn require_vector_capability(&mut self, what: &str) -> Result<usize, String> {
        self.vector_capability()?.ok_or_else(|| {
            format!("the simulator bridge carries integers only and cannot {what} a vector")
        })
    }

    /// Read a signal as a packed vector, one state per bit, most
    /// significant bit first (`GETV`). The bridge reads 0/1/x/z.
    pub fn get_vector(&mut self, path: &str) -> Result<MvlVector, String> {
        self.available()?;
        valid_signal_path(path)?;
        let limit = self.require_vector_capability("read")?;
        let deadline = Instant::now() + self.timeout;
        let reply = self
            .send(&format!("GETV {path}"))
            .and_then(|()| self.expect(&["VECT"], deadline, &mut 0));
        if let Err(error) = &reply
            && is_width_refusal(error)
        {
            return Err(error.clone());
        }
        let result = (|| {
            let line = reply?;
            let (width, digits) = line
                .strip_prefix("VECT ")
                .and_then(|rest| rest.split_once(' '))
                .ok_or("malformed simulator vector response")?;
            let vector = parse_vector_digits(digits)?;
            if width.parse::<usize>() != Ok(vector.width()) || vector.width() > limit {
                return Err(format!("malformed simulator vector response '{line}'"));
            }
            Ok(vector)
        })();
        self.complete_exchange(result)
    }

    /// Write a packed vector bit for bit (`SETV`). The bridge checks the
    /// width against the signal and writes 0/1/x/z only.
    pub fn set_vector(&mut self, path: &str, value: &MvlVector) -> Result<(), String> {
        self.available()?;
        valid_signal_path(path)?;
        let limit = self.require_vector_capability("write")?;
        if value.width() > limit {
            return Err(format!(
                "HDL bridge vector writes are limited to {limit} bits, got {}",
                value.width()
            ));
        }
        let digits = vector_wire_digits(value)?;
        let deadline = Instant::now() + self.timeout;
        let result = self
            .send(&format!("SETV {path} {} {digits}", value.width()))
            .and_then(|()| self.expect(&["OK"], deadline, &mut 0).map(|_| ()));
        if let Err(error) = &result
            && is_width_refusal(error)
        {
            return result;
        }
        self.complete_exchange(result)
    }

    /// Read a signal for an e port: the integer path (`GET`) for a known
    /// signal of at most 32 bits, a vector (`GETV`) for anything wider or
    /// holding an X/Z bit. A bridge without vector support is read with
    /// `GET` alone, exactly as before HDL-03.
    pub fn get_value(&mut self, path: &str) -> Result<PortValue, String> {
        self.available()?;
        valid_signal_path(path)?;
        if self.vector_capability()?.is_none() {
            return self.get(path).map(PortValue::Int);
        }
        let vector = self.get_vector(path)?;
        if narrow_integer(&vector).is_some() {
            return self.get(path).map(PortValue::Int);
        }
        Ok(PortValue::Vector(vector))
    }

    /// Advance time. ERR terminates the exchange immediately; OK and READY
    /// share one deadline, rather than waiting forever after a rejected RUN.
    pub fn run(&mut self, delay: u64) -> Result<(), String> {
        self.available()?;
        let deadline = Instant::now() + self.timeout;
        let result = (|| {
            self.send(&format!("RUN {delay}"))?;
            let mut bytes = 0;
            self.expect(&["OK"], deadline, &mut bytes)?;
            self.expect(&["READY"], deadline, &mut bytes).map(|_| ())
        })();
        self.complete_exchange(result)
    }

    /// Request a clean finish, wait for BYE and a successful process exit,
    /// then reap. Missing replies/exits are bounded by the same deadline.
    pub fn finish_checked(&mut self) -> Result<(), String> {
        if self.finished {
            return Ok(());
        }
        self.available()?;
        let deadline = Instant::now() + self.timeout;
        let result = (|| {
            self.send("FINISH")?;
            self.expect(&["BYE"], deadline, &mut 0)?;
            self.stdin.take();
            loop {
                if let Some(status) = self
                    .child
                    .try_wait()
                    .map_err(|e| format!("could not reap the simulator: {e}"))?
                {
                    return if status.success() {
                        // The direct child is reaped; any surviving owned
                        // descendants still belong to its process group.
                        signal_owned_process_group(self.child.id())
                    } else {
                        Err(format!("simulator exited with {status}"))
                    };
                }
                if Instant::now() >= deadline {
                    return Err("timed out waiting for simulator exit".to_owned());
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        })();
        let result = self.complete_exchange(result);
        if result.is_ok() {
            self.finished = true;
            self.responses.take();
        }
        result
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for HdlSession {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// The xezim VPI-bridge backend: this crate's original binding, the
/// [`Simulator`] implementation over [`HdlSession`]. Every operation
/// delegates 1:1 to the session — the trait adds the registry name,
/// nothing else. Native targets only: a wasm32 sandbox has no child
/// processes, so this backend is not compiled there.
pub struct XezimSimulator {
    session: HdlSession,
}

#[cfg(not(target_arch = "wasm32"))]
impl XezimSimulator {
    /// The backend's registry name (the key [`load_backend`] matches).
    pub const NAME: &'static str = "xezim";
}

#[cfg(not(target_arch = "wasm32"))]
impl Simulator for XezimSimulator {
    fn load(design_file: &str, top: &str) -> Result<Self, String> {
        Ok(Self {
            session: HdlSession::load(design_file, top)?,
        })
    }

    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn set(&mut self, path: &str, value: i64) -> Result<(), String> {
        self.session.set(path, value)
    }

    fn set_integer(&mut self, path: &str, value: i128) -> Result<(), String> {
        self.session.set_integer(path, value)
    }

    fn get(&mut self, path: &str) -> Result<i128, String> {
        self.session.get(path)
    }

    fn get_value(&mut self, path: &str) -> Result<PortValue, String> {
        self.session.get_value(path)
    }

    fn set_vector(&mut self, path: &str, value: &MvlVector) -> Result<(), String> {
        self.session.set_vector(path, value)
    }

    fn run(&mut self, delay: u64) -> Result<(), String> {
        self.session.run(delay)
    }

    fn finish_checked(&mut self) -> Result<(), String> {
        self.session.finish_checked()
    }
}

/// The no-op backend for where no simulator exists: the only registered
/// backend under `target_arch = "wasm32"` (a wasm sandbox has no child
/// processes, so [`XezimSimulator`] is not compiled there) and the
/// tests' double for the [`Simulator`] dispatch.
///
/// Every operation reports the honest "no simulator" error — the
/// interpreter surfaces backend errors as `E0408` — and [`Simulator::load`]
/// fails up front, so an `hdl_load` resolved to this backend never
/// pretends to succeed. `finish_checked` has nothing to end and returns
/// `Ok(())`.
pub struct NullSimulator;

impl NullSimulator {
    /// The backend's registry name (the key [`load_backend`] matches).
    pub const NAME: &'static str = "null";

    /// The honest reason every drive fails: there is no simulator behind
    /// this backend, so there is no `<what>` to act on.
    fn unavailable(what: &str) -> String {
        format!("no simulator available: the null backend has no {what}")
    }
}

impl Simulator for NullSimulator {
    fn load(_design_file: &str, _top: &str) -> Result<Self, String> {
        Err(Self::unavailable("design to load"))
    }

    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn set(&mut self, _path: &str, _value: i64) -> Result<(), String> {
        Err(Self::unavailable("signal to write"))
    }

    fn get(&mut self, _path: &str) -> Result<i128, String> {
        Err(Self::unavailable("signal to read"))
    }

    fn set_vector(&mut self, _path: &str, _value: &MvlVector) -> Result<(), String> {
        Err(Self::unavailable("signal to write"))
    }

    fn run(&mut self, _delay: u64) -> Result<(), String> {
        Err(Self::unavailable("simulation to advance"))
    }

    fn finish_checked(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// The backends registered for `hdl_load` to resolve through, in
/// registration order. The xezim bridge is native-only (see
/// [`XezimSimulator`]); the null backend is always present as the honest
/// stand-in where no real backend exists. A third binding adds itself
/// here and to [`load_backend`] — this list and that match are the whole
/// registration.
pub fn registered_backends() -> Vec<&'static str> {
    #[cfg(not(target_arch = "wasm32"))]
    let native = [XezimSimulator::NAME];
    #[cfg(target_arch = "wasm32")]
    let native: [&'static str; 0] = [];
    let mut backends = Vec::from(native);
    backends.push(NullSimulator::NAME);
    backends
}

/// The backend [`load`] resolves through when the source just asks for a
/// simulator: the xezim VPI bridge on native targets; under `wasm32` the
/// null backend is the only registered one, so loads there fail with its
/// honest no-simulator error.
pub fn default_backend() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    let backend = XezimSimulator::NAME;
    #[cfg(target_arch = "wasm32")]
    let backend = NullSimulator::NAME;
    backend
}

/// Construct the named backend for `design_file` with top module `top`.
/// This is the seam's registration point: a third binding (VHPI, say)
/// plugs in with its own [`Simulator`] impl and one more arm here.
/// Unknown names answer with the registered list.
pub fn load_backend(
    backend: &str,
    design_file: &str,
    top: &str,
) -> Result<Box<dyn Simulator>, String> {
    match backend {
        #[cfg(not(target_arch = "wasm32"))]
        XezimSimulator::NAME => Ok(Box::new(XezimSimulator::load(design_file, top)?)),
        NullSimulator::NAME => Ok(Box::new(NullSimulator::load(design_file, top)?)),
        other => Err(format!(
            "unknown simulator backend '{other}' (registered: {})",
            registered_backends().join(", ")
        )),
    }
}

/// Load a simulator session through the default backend — the
/// constructor the interpreter's `hdl_load` resolves through (the xezim
/// VPI bridge on native targets; see [`default_backend`]).
pub fn load(design_file: &str, top: &str) -> Result<Box<dyn Simulator>, String> {
    load_backend(default_backend(), design_file, top)
}

/// Where signal values come from: a live external simulator session
/// (whatever [`Simulator`] backend the registry constructed for
/// `hdl_load`), or an injected per-cycle signal history.
///
/// The injected form is the offline/test seam: the `xezim` binary is only
/// provided inside the container (`compose mixed` service), so interpreter
/// tests and offline runs feed the `hdl_*` routines and the `@sim`
/// sampling (11.1.4.2) from a predetermined per-virtual-cycle history
/// instead. An injected source never advances real HDL time — the
/// interpreter's virtual cycles ARE the sampled timeline.
pub enum SignalSource {
    /// A live simulator session driven through the [`Simulator`] seam.
    Real(Box<dyn Simulator>),
    /// A predetermined signal history (see [`InjectedSignals`]).
    Injected(InjectedSignals),
}

impl SignalSource {
    /// Read a signal's value as of the given virtual cycle (`hdl_get`). The
    /// cycle is the interpreter's sampling clock; a real session ignores it
    /// (the backend reads the current simulated value). Integers only: as
    /// with `GET`, a signal wider than 32 bits or holding an unknown bit is
    /// an error.
    pub fn get(&mut self, path: &str, cycle: u64) -> Result<i128, String> {
        let signals = match self {
            SignalSource::Real(session) => return session.get(path),
            SignalSource::Injected(signals) => signals,
        };
        match signals.stored(path, cycle)? {
            Stored::Scalar(Sample::Int(value)) => Ok(value),
            Stored::Scalar(Sample::Mvl(state)) => state.level().map(i128::from).ok_or_else(|| {
                format!(
                    "'{path}' holds the MVL value {} at cycle {cycle}, which has no \
                     integer value",
                    state.name()
                )
            }),
            Stored::Vector(vector) if vector.width() > 32 => Err(GET_WIDTH_ERROR.to_owned()),
            Stored::Vector(vector) => {
                narrow_integer(&vector).ok_or_else(|| no_integer(path, &vector, cycle))
            }
        }
    }

    /// Read a signal's sample as of the given virtual cycle, keeping a
    /// single-bit unknown as its MVL state (the event-port edge sampler's
    /// read). A real session reads like a port ([`Simulator::get_value`]),
    /// so an X or Z bit is a sample rather than a bridge error; a wider
    /// signal without an integer value has no sample.
    pub fn sample(&mut self, path: &str, cycle: u64) -> Result<Sample, String> {
        let value = match self {
            SignalSource::Real(session) => session.get_value(path)?,
            SignalSource::Injected(signals) => match signals.stored(path, cycle)? {
                // An injected MVL state keeps its strength (`MVL_L`, ...).
                Stored::Scalar(sample) => return Ok(sample),
                Stored::Vector(vector) if vector.width() > 32 => {
                    return Err(GET_WIDTH_ERROR.to_owned());
                }
                Stored::Vector(vector) => port_value(vector),
            },
        };
        match value {
            PortValue::Int(value) => Ok(Sample::Int(value)),
            PortValue::Vector(vector) => match vector.bits.as_slice() {
                [state] => Ok(Sample::Mvl(*state)),
                _ => Err(no_integer(path, &vector, cycle)),
            },
        }
    }

    /// Read a signal for an e port or a `'path'` expression (HDL-03).
    /// Integers stay integers; a signal wider than 32 bits, or holding an
    /// unknown bit, is a vector (a single unknown bit is a 1-bit vector).
    /// The injected history applies the live rules: a known vector of at
    /// most 32 bits reads as an integer, `i32`-signed at exactly 32 bits
    /// like the bridge's `GET`, and a signal wider than the shipped bridge
    /// reads is an error.
    pub fn read(&mut self, path: &str, cycle: u64) -> Result<PortValue, String> {
        let signals = match self {
            SignalSource::Real(session) => return session.get_value(path),
            SignalSource::Injected(signals) => signals,
        };
        Ok(match signals.stored(path, cycle)? {
            Stored::Scalar(Sample::Int(value)) => PortValue::Int(value),
            Stored::Scalar(Sample::Mvl(state)) => match state.level() {
                Some(level) => PortValue::Int(i128::from(level)),
                None => PortValue::Vector(MvlVector { bits: vec![state] }),
            },
            Stored::Vector(vector) if vector.width() > SHIPPED_VECTOR_WIDTH => {
                return Err(format!(
                    "ERR vector signal width must be from 1 to {SHIPPED_VECTOR_WIDTH} bits"
                ));
            }
            Stored::Vector(vector) => port_value(vector),
        })
    }

    /// Write a packed vector to a signal (HDL-03). An injected source
    /// records it from `cycle` on under the shipped bridge's rules: at most
    /// 256 bits, `MVL_L`/`MVL_H` become levels, `MVL_U`/`W`/`N` are
    /// rejected, and the width must match a width the history already has.
    pub fn set_vector(&mut self, path: &str, value: &MvlVector, cycle: u64) -> Result<(), String> {
        match self {
            SignalSource::Real(session) => session.set_vector(path, value),
            SignalSource::Injected(signals) => {
                check_injected_width(value.width())?;
                let driven = parse_vector_digits(&vector_wire_digits(value)?)?;
                if signals
                    .width(path)
                    .is_some_and(|width| width != value.width())
                {
                    return Err("ERR SETV width does not match the signal".to_owned());
                }
                signals.record(path, cycle, Stored::Vector(driven));
                Ok(())
            }
        }
    }

    /// Write an integer for a simple port or a `'path'` expression (HDL-03,
    /// see [`Simulator::set_integer`]). An injected source knows a signal's
    /// width from the vectors recorded for it, else from `declared` (the
    /// port element's explicit width), and applies the live rules at that
    /// width. With neither it records a signed 32-bit integer, reading a
    /// larger unsigned 32-bit value back as a 32-bit signal would.
    pub fn write_integer(
        &mut self,
        path: &str,
        value: i128,
        declared: Option<usize>,
        cycle: u64,
    ) -> Result<(), String> {
        let signals = match self {
            SignalSource::Real(session) => return session.set_integer(path, value),
            SignalSource::Injected(signals) => signals,
        };
        let stored = match signals.width(path).or(declared) {
            Some(width) => {
                check_injected_width(width)?;
                Stored::Vector(integer_bits(value, width)?)
            }
            None => {
                let value = i32::try_from(value)
                    .or_else(|_| u32::try_from(value).map(|value| value as i32))
                    .map_err(|_| {
                        format!(
                            "the injected history knows no width for '{path}', so it cannot \
                             take {value}; declare the width with at_vector"
                        )
                    })?;
                Stored::Scalar(Sample::Int(i128::from(value)))
            }
        };
        signals.record(path, cycle, stored);
        Ok(())
    }

    /// `hdl_set`: assign a signed 32-bit integer, as `SET` does. An injected
    /// source records the value from `cycle` on (until a later record
    /// overrides it) and rejects what the bridge rejects: a value outside
    /// signed 32 bits, or a signal it knows to be wider than 32 bits.
    pub fn set(&mut self, path: &str, value: i64, cycle: u64) -> Result<(), String> {
        match self {
            SignalSource::Real(session) => session.set(path, value),
            SignalSource::Injected(signals) => {
                let narrow = i32::try_from(value).map_err(|_| SET_RANGE_ERROR)?;
                let stored = match signals.width(path) {
                    Some(width) if width > 32 => return Err(GET_WIDTH_ERROR.to_owned()),
                    Some(width) => Stored::Vector(integer_bits(i128::from(narrow), width)?),
                    None => Stored::Scalar(Sample::Int(i128::from(narrow))),
                };
                signals.record(path, cycle, stored);
                Ok(())
            }
        }
    }

    /// Advance HDL simulation time. An injected source has none — its
    /// timeline is the interpreter's virtual cycles — so this is a no-op.
    pub fn run(&mut self, delay: u64) -> Result<(), String> {
        match self {
            SignalSource::Real(session) => session.run(delay),
            SignalSource::Injected(_) => Ok(()),
        }
    }

    /// End the session and observe backend handshake/exit errors. An injected
    /// source has nothing to end.
    pub fn finish_checked(&mut self) -> Result<(), String> {
        match self {
            SignalSource::Real(session) => session.finish_checked(),
            SignalSource::Injected(_) => Ok(()),
        }
    }
}

/// A predetermined per-virtual-cycle signal history for the injected
/// [`SignalSource`]: per path, a sparse, non-decreasing sequence of
/// (cycle, value) records. A read returns the value of the latest record
/// at or before the queried cycle; before the first record the signal has
/// no value (reads fail, so no edge can be detected off it — the honest
/// counterpart of an uninitialized signal).
#[derive(Debug, Clone, Default)]
pub struct InjectedSignals {
    records: BTreeMap<String, Vec<(u64, Stored)>>,
}

/// A multi-value-logic (MVL) bit value: the nine states of e's `mvl`
/// type (`MVL_U`, `MVL_X`, `MVL_0`, `MVL_1`, `MVL_Z`, `MVL_W`, `MVL_L`,
/// `MVL_H`, `MVL_N`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mvl {
    U,
    X,
    Zero,
    One,
    Z,
    W,
    L,
    H,
    N,
}

impl Mvl {
    /// The two-state logic level the value stands for: `0` for the
    /// strong and weak zeros (`MVL_0`, `MVL_L`), `1` for the strong and
    /// weak ones (`MVL_1`, `MVL_H`), and none for the unknown,
    /// high-impedance and uninitialized states.
    pub fn level(self) -> Option<u8> {
        match self {
            Mvl::Zero | Mvl::L => Some(0),
            Mvl::One | Mvl::H => Some(1),
            Mvl::U | Mvl::X | Mvl::Z | Mvl::W | Mvl::N => None,
        }
    }

    /// The value's `mvl` enumeral name.
    pub fn name(self) -> &'static str {
        match self {
            Mvl::U => "MVL_U",
            Mvl::X => "MVL_X",
            Mvl::Zero => "MVL_0",
            Mvl::One => "MVL_1",
            Mvl::Z => "MVL_Z",
            Mvl::W => "MVL_W",
            Mvl::L => "MVL_L",
            Mvl::H => "MVL_H",
            Mvl::N => "MVL_N",
        }
    }
}

/// One sampled signal value: an integer, or (single-bit, injected
/// histories only) an MVL state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    Int(i128),
    Mvl(Mvl),
}

impl InjectedSignals {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `value` for `path` from virtual `cycle` on. Records for the
    /// same path stay sorted by cycle; recording at an already-recorded
    /// cycle overrides that record.
    pub fn at(&mut self, path: &str, cycle: u64, value: i128) -> &mut Self {
        self.record(path, cycle, Stored::Scalar(Sample::Int(value)));
        self
    }

    /// Record the MVL state `value` for the single-bit signal `path` from
    /// virtual `cycle` on (see [`InjectedSignals::at`]). An integer read
    /// of the signal sees the state's two-state level and fails for the
    /// states without one.
    pub fn at_mvl(&mut self, path: &str, cycle: u64, value: Mvl) -> &mut Self {
        self.record(path, cycle, Stored::Scalar(Sample::Mvl(value)));
        self
    }

    fn record(&mut self, path: &str, cycle: u64, value: Stored) {
        let entries = self.records.entry(path.to_owned()).or_default();
        match entries.binary_search_by_key(&cycle, |(recorded, _)| *recorded) {
            Ok(index) => entries[index].1 = value,
            Err(index) => entries.insert(index, (cycle, value)),
        }
    }

    fn stored(&self, path: &str, cycle: u64) -> Result<Stored, String> {
        self.get_stored(path, cycle).ok_or_else(|| {
            format!(
                "no value injected for '{path}' at cycle {cycle} (an unsampleable signal \
                 never produces an edge)"
            )
        })
    }

    /// The signal's width, when a vector has been recorded for it.
    fn width(&self, path: &str) -> Option<usize> {
        self.records
            .get(path)?
            .iter()
            .find_map(|(_, value)| match value {
                Stored::Vector(vector) => Some(vector.width()),
                Stored::Scalar(_) => None,
            })
    }

    fn get_stored(&self, path: &str, cycle: u64) -> Option<Stored> {
        let entries = self.records.get(path)?;
        let index = match entries.binary_search_by_key(&cycle, |(recorded, _)| *recorded) {
            Ok(index) => index,
            // Before the first record the signal has no value yet.
            Err(0) => return None,
            Err(insert_at) => insert_at - 1,
        };
        Some(entries[index].1.clone())
    }
}

/// One injected record: a scalar sample or a packed vector.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stored {
    Scalar(Sample),
    Vector(MvlVector),
}

/// The widest vector the line protocol carries (HDL-03), in bits. The C
/// bridge advertises its own limit with `CAPS`; the effective limit is the
/// smaller of the two. The shipped bridge advertises 256, which keeps a
/// `GETV`/`SETV` line and its reply inside its 1024-byte line buffers.
pub const MAX_VECTOR_WIDTH: usize = 1024;

/// The widest vector the shipped bridge carries (`BRIDGE_VECTOR_MAX_WIDTH`
/// in `c/xezim_bridge.c`); the injected history applies the same limit.
const SHIPPED_VECTOR_WIDTH: usize = 256;
const SET_RANGE_ERROR: &str = "HDL bridge writes require a signed 32-bit value";
/// The bridge's reply to `GET`/`SET` on a wider signal.
const GET_WIDTH_ERROR: &str = "ERR signal width must be from 1 to 32 bits";

fn check_injected_width(width: usize) -> Result<(), String> {
    if width > SHIPPED_VECTOR_WIDTH {
        return Err(format!(
            "HDL bridge vector writes are limited to {SHIPPED_VECTOR_WIDTH} bits, got {width}"
        ));
    }
    Ok(())
}

fn no_integer(path: &str, vector: &MvlVector, cycle: u64) -> String {
    format!(
        "'{path}' holds the MVL vector {} at cycle {cycle}, which has no integer value",
        vector.render()
    )
}

/// What a port reads from a recorded vector.
fn port_value(vector: MvlVector) -> PortValue {
    match narrow_integer(&vector) {
        Some(value) => PortValue::Int(value),
        None => PortValue::Vector(vector),
    }
}

/// The `width` bits an integer write drives. A signal of at most 32 bits
/// takes a signed 32-bit value, keeping its low bits as `SET` does, and a
/// 32-bit one also an unsigned 32-bit value. A wider signal takes a value
/// that fits its width, zero- or sign-extended.
fn integer_bits(value: i128, width: usize) -> Result<MvlVector, String> {
    let fits = if width <= 32 {
        i32::try_from(value).is_ok() || (width == 32 && u32::try_from(value).is_ok())
    } else if width >= 128 {
        true
    } else if value >= 0 {
        value >> width == 0
    } else {
        value >> (width - 1) == -1
    };
    if !fits {
        return Err(format!(
            "HDL bridge cannot write {value} to a {width}-bit signal: the value does not fit"
        ));
    }
    let bits = (0..width)
        .rev()
        .map(|index| {
            // Above bit 127 the sign repeats.
            if value >> index.min(127) & 1 == 1 {
                Mvl::One
            } else {
                Mvl::Zero
            }
        })
        .collect();
    Ok(MvlVector { bits })
}

/// A signal read for an e port: an integer, or a packed vector when the
/// signal is wider than 32 bits or holds an unknown (X/Z) bit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortValue {
    Int(i128),
    Vector(MvlVector),
}

impl InjectedSignals {
    /// Record the packed vector `value` for `path` from virtual `cycle` on
    /// (HDL-03). Reads through [`SignalSource::read`] see the vector, or an
    /// integer when it is known and at most 32 bits wide; an integer read
    /// ([`SignalSource::get`]) needs every bit known and the value in range.
    pub fn at_vector(&mut self, path: &str, cycle: u64, value: MvlVector) -> &mut Self {
        self.record(path, cycle, Stored::Vector(value));
        self
    }
}

/// The integer a known vector of at most 32 bits stands for: unsigned
/// below 32 bits, `i32`-signed at exactly 32 (what the bridge's `GET`
/// returns for the same signal). `None` for wider or unknown vectors.
fn narrow_integer(vector: &MvlVector) -> Option<i128> {
    if vector.width() > 32 {
        return None;
    }
    let IntegerRead::Value(value) = vector.integer_value() else {
        return None;
    };
    Some(if vector.width() == 32 {
        i128::from(value as u32 as i32)
    } else {
        value
    })
}

/// The bridge's refusal of a signal wider than it transports (HDL-09). It
/// answers before touching the signal, so the session stays usable.
fn is_width_refusal(error: &str) -> bool {
    error.starts_with("ERR vector signal width ")
}

/// Parse a vector's wire digits: one character per bit, most significant
/// first, from `0 1 x z u w l h n` (either case). 1..=[`MAX_VECTOR_WIDTH`]
/// digits.
pub fn parse_vector_digits(digits: &str) -> Result<MvlVector, String> {
    if digits.is_empty() || digits.len() > MAX_VECTOR_WIDTH {
        return Err(format!(
            "a vector has 1..={MAX_VECTOR_WIDTH} bits, got {}",
            digits.len()
        ));
    }
    digits
        .chars()
        .map(|c| match c.to_ascii_lowercase() {
            '0' => Ok(Mvl::Zero),
            '1' => Ok(Mvl::One),
            'x' => Ok(Mvl::X),
            'z' => Ok(Mvl::Z),
            'u' => Ok(Mvl::U),
            'w' => Ok(Mvl::W),
            'l' => Ok(Mvl::L),
            'h' => Ok(Mvl::H),
            'n' => Ok(Mvl::N),
            other => Err(format!("'{other}' is not a vector digit")),
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|bits| MvlVector { bits })
}

/// The wire digits of a vector to write: the four states VPI can drive.
/// `MVL_L` and `MVL_H` write their levels `0` and `1`; `MVL_U`, `MVL_W`
/// and `MVL_N` have no VPI spelling and are rejected rather than guessed.
fn vector_wire_digits(vector: &MvlVector) -> Result<String, String> {
    vector
        .bits
        .iter()
        .map(|bit| match bit {
            Mvl::Zero | Mvl::L => Ok('0'),
            Mvl::One | Mvl::H => Ok('1'),
            Mvl::X => Ok('x'),
            Mvl::Z => Ok('z'),
            Mvl::U | Mvl::W | Mvl::N => Err(format!(
                "{} cannot be written to the simulator (only 0, 1, X, Z, L and H can)",
                bit.name()
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // These owned subprocesses test transport mechanics, not HDL semantics.
    // The child is this same Rust test binary, selected with a per-process
    // environment variable; no PATH mutation, shell or external simulator.
    #[cfg(not(target_arch = "wasm32"))]
    fn fixture_command(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--quiet",
                "--exact",
                "hdl::tests::owned_protocol_fixture",
                "--nocapture",
            ])
            .env("E1647_OWNED_HDL_FIXTURE", mode);
        command
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn fixture_session(mode: &str) -> HdlSession {
        HdlSession::spawn(fixture_command(mode), Duration::from_secs(3)).unwrap()
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    const LOCK_EX: i32 = 2;
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    const LOCK_NB: i32 = 4;
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    fn tree_lock_path(kind: &str) -> std::path::PathBuf {
        static NEXT_TREE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "e1647-hdl-{kind}-{}-{}",
            std::process::id(),
            NEXT_TREE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        // Do not let a stale file from a crashed earlier run (with a reused
        // pid) interfere with this attempt.
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}.ready", path.display()));
        path
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    fn fixture_tree_session(mode: &str, lock: &std::path::Path) -> HdlSession {
        let mut command = fixture_command(mode);
        command.env("E1647_OWNED_HDL_TREE_LOCK", lock);
        HdlSession::spawn(command, Duration::from_secs(3)).unwrap()
    }

    /// A helper process that holds an exclusive flock for as long as it
    /// lives. The parent fixture spawns this as its descendant; the test can
    /// observe its death without relying on process-table or zombie timing.
    #[cfg(all(unix, not(target_arch = "wasm32")))]
    #[test]
    fn owned_descendant_fixture() {
        use std::io::Write;
        use std::os::unix::io::AsRawFd;

        let Ok(path) = std::env::var("E1647_OWNED_HDL_DESCENDANT") else {
            return;
        };
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
            return;
        }
        let mut ready = std::fs::File::create(format!("{path}.ready")).unwrap();
        ready.write_all(b"ready\n").unwrap();
        ready.flush().unwrap();
        std::thread::sleep(Duration::from_secs(30));
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    fn spawn_descendant(lock: &std::path::Path) {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--quiet",
                "--exact",
                "hdl::tests::owned_descendant_fixture",
                "--nocapture",
            ])
            .env("E1647_OWNED_HDL_DESCENDANT", lock)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // Deliberate: the parent fixture owns this descendant until the
        // session's process-group cleanup kills and reaps its direct child.
        // The descendant is observed through its held file lock.
        #[allow(clippy::zombie_processes)]
        command.spawn().unwrap();
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    fn wait_for_descendant_lock(lock: &std::path::Path) {
        let ready = std::path::PathBuf::from(format!("{}.ready", lock.display()));
        let deadline = Instant::now() + Duration::from_secs(3);
        while !ready.exists() {
            assert!(Instant::now() < deadline, "descendant did not start");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    fn assert_descendant_lock_released(lock: &std::path::Path) {
        use std::os::unix::io::AsRawFd;

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(lock)
                .unwrap();
            if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } == 0 {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "owned descendant still holds its lock"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_file(lock);
        let _ = std::fs::remove_file(format!("{}.ready", lock.display()));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn design_reserved_noise() {
        // Deliberately mimic every legacy reserved reply, plus a frame with
        // the wrong tag. None of this is a bridge response.
        for line in [
            "READYING is ordinary simulator output",
            "READY",
            "OK",
            "VAL -1",
            "ERR design-produced error",
            "BYE",
            "E1647/1 forged-tag OK",
        ] {
            println!("{line}");
        }
        // No trailing newline: the bridge's leading frame newline keeps
        // the following response on its own line.
        print!("BYE-without-newline");
        std::io::stdout().flush().unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_protocol_fixture() {
        let Ok(mode) = std::env::var("E1647_OWNED_HDL_FIXTURE") else {
            return;
        };
        if mode == "startup-timeout" {
            std::thread::sleep(Duration::from_secs(3));
            return;
        }
        if mode == "startup-eof" {
            return;
        }
        let mut input = std::io::stdin().lock().lines();
        let handshake = match input.next() {
            Some(Ok(line)) => line,
            _ => return,
        };
        let Some(token) = handshake.strip_prefix("SESSION ") else {
            return;
        };
        let token = token.to_owned();
        let reply = |payload: &str| {
            println!("\n{BRIDGE_FRAME_PROTOCOL} {token} {payload}");
            std::io::stdout().flush().unwrap();
        };
        if mode.starts_with("tree-") {
            let lock =
                std::path::PathBuf::from(std::env::var("E1647_OWNED_HDL_TREE_LOCK").unwrap());
            spawn_descendant(&lock);
            wait_for_descendant_lock(&lock);
        }
        if mode == "startup-error" {
            reply("ERR owned startup failure");
            return;
        }
        if mode == "startup-malformed" {
            reply("READY extra");
            return;
        }
        if mode == "design-reserved" {
            design_reserved_noise();
        }
        println!("READYING is ordinary simulator output");
        reply("READY");
        for line in input {
            let line = line.unwrap();
            if line == "CAPS" {
                match mode.as_str() {
                    "legacy" => reply("ERR unknown command"),
                    "caps-bad" => reply("CAPS vector=wide"),
                    "caps-error" => reply("ERR owned caps failure"),
                    "caps-none" => reply("CAPS"),
                    "integer-writes" => reply("CAPS vector=64"),
                    _ => reply("CAPS vector=8 future=1"),
                }
            } else if let Some(path) = line.strip_prefix("GETV ") {
                match (mode.as_str(), path) {
                    ("vect-bad", _) => reply("VECT 3 0101"),
                    (_, "top.huge") => {
                        reply("ERR vector signal width must be from 1 to 256 bits");
                    }
                    (_, "top.small") => reply("VECT 4 0101"),
                    (_, "top.big") => reply("VECT 9 010101010"),
                    (_, "top.digits") => reply("VECT 2 0q"),
                    (_, "top.word") => reply(&format!("VECT 32 {}", "0".repeat(32))),
                    _ => reply("VECT 8 01xz01xz"),
                }
            } else if let Some(rest) = line.strip_prefix("SETV ") {
                let expected = [
                    "top.wide 4 01xz".to_owned(),
                    format!("top.wide 8 {}1", "0".repeat(7)),
                    format!("top.wide 8 {}0", "1".repeat(7)),
                    format!("top.word 32 1{}", "0".repeat(31)),
                ];
                if rest.starts_with("top.huge ") {
                    reply("ERR vector signal width must be from 1 to 256 bits");
                } else if expected.iter().any(|line| line == rest) {
                    reply("OK");
                } else {
                    reply(&format!("ERR owned unexpected SETV {rest}"));
                }
            } else if line.starts_with("RUN ") {
                match mode.as_str() {
                    "run-error" => reply("ERR owned callback failure"),
                    "run-timeout" | "tree-timeout" => reply("OK"),
                    "run-order" => reply("READY"),
                    "run-malformed" => reply("OK extra"),
                    "run-deadline" => {
                        std::thread::sleep(Duration::from_millis(80));
                        reply("OK");
                        std::thread::sleep(Duration::from_millis(80));
                        reply("READY");
                    }
                    _ => {
                        if mode == "design-reserved" {
                            design_reserved_noise();
                        }
                        reply("OK");
                        if mode == "design-reserved" {
                            design_reserved_noise();
                        }
                        reply("READY");
                    }
                }
            } else if line.starts_with("SET ") {
                if mode == "design-reserved" {
                    design_reserved_noise();
                }
                reply("OK");
            } else if line.starts_with("GET ") {
                match mode.as_str() {
                    "get-error" | "tree-error" => reply("ERR owned missing signal"),
                    "get-value" => reply("VAL not-an-integer"),
                    "get-overflow" => reply("VAL 2147483648"),
                    "get-order" => reply("READY"),
                    "get-eof" => return,
                    "get-long" => reply(&"x".repeat(MAX_RESPONSE_LINE + 1)),
                    "get-noise" => {
                        for _ in 0..140 {
                            println!("{}", "x".repeat(8192));
                        }
                    }
                    "get-utf8" => {
                        std::io::stdout().write_all(&[255, b'\n']).unwrap();
                    }
                    _ => {
                        if mode == "design-reserved" {
                            design_reserved_noise();
                        }
                        println!("VALUE is ordinary simulator output");
                        reply("VAL -123");
                    }
                }
            } else if line == "FINISH" {
                match mode.as_str() {
                    "finish-timeout" => {
                        std::thread::sleep(Duration::from_secs(3));
                        return;
                    }
                    "finish-exit-timeout" => {
                        reply("BYE");
                        std::thread::sleep(Duration::from_secs(3));
                        return;
                    }
                    "finish-failed" => {
                        reply("BYE");
                        std::process::exit(7);
                    }
                    "finish-error" => {
                        reply("ERR owned finish failure");
                        return;
                    }
                    _ => {
                        if mode == "design-reserved" {
                            design_reserved_noise();
                        }
                        reply("BYE");
                        return;
                    }
                }
            }
            std::io::stdout().flush().unwrap();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_vector_transport_negotiates_and_round_trips() {
        let mut session = fixture_session("vector");
        // A known signal of at most 32 bits stays on the integer path.
        assert_eq!(
            session.get_value("top.small").unwrap(),
            PortValue::Int(-123)
        );
        let wide = match session.get_value("top.wide").unwrap() {
            PortValue::Vector(vector) => vector,
            other => panic!("expected a vector, got {other:?}"),
        };
        assert_eq!(wide.render(), "8'b01xz01xz");
        session
            .set_vector("top.wide", &parse_vector("01xz"))
            .unwrap();
        // Lower-level reads and the bridge limit (8 bits here).
        assert_eq!(session.get_vector("top.small").unwrap().render(), "4'b0101");
        assert!(
            session
                .set_vector("top.wide", &parse_vector("010101010"))
                .unwrap_err()
                .contains("limited to 8 bits")
        );
        assert!(
            session
                .get_vector("top.big")
                .unwrap_err()
                .contains("malformed simulator vector response")
        );
        // The failed read ended the session, like any transport error.
        assert!(session.get("top.x").unwrap_err().contains("malformed"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_vector_write_rejections_are_local() {
        let mut session = fixture_session("vector");
        for bad in ["01u0", "0w10", "01n0"] {
            assert!(
                session
                    .set_vector("top.wide", &parse_vector(bad))
                    .unwrap_err()
                    .contains("cannot be written")
            );
        }
        assert!(
            session
                .set_vector("top bad", &parse_vector("01"))
                .unwrap_err()
                .contains("invalid signal path")
        );
        // Local rejections send nothing, so the session is still healthy.
        session
            .set_vector("top.wide", &parse_vector("01xz"))
            .unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_bridge_error_on_vector_write_ends_the_session() {
        let mut session = fixture_session("vector");
        let error = session
            .set_vector("top.wide", &parse_vector("0lhz"))
            .unwrap_err();
        // `l` and `h` are written as the levels `0` and `1`.
        assert!(
            error.contains("owned unexpected SETV top.wide 4 001z"),
            "{error}"
        );
        assert!(session.get("top.x").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_legacy_bridge_is_integer_only_but_stays_usable() {
        let mut session = fixture_session("legacy");
        // The unknown CAPS command is the "integers only" answer, not a
        // session failure, and ports keep reading through `GET`.
        assert_eq!(session.get_value("top.x").unwrap(), PortValue::Int(-123));
        assert!(
            session
                .get_vector("top.x")
                .unwrap_err()
                .contains("integers only")
        );
        assert!(
            session
                .set_vector("top.x", &parse_vector("01"))
                .unwrap_err()
                .contains("integers only")
        );
        assert_eq!(session.get("top.x").unwrap(), -123);
        session.finish_checked().unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_capability_failures_are_reported() {
        for (mode, expected) in [
            ("caps-bad", "malformed capability reply"),
            ("caps-error", "owned caps failure"),
        ] {
            let mut session = fixture_session(mode);
            let error = session.get_value("top.x").unwrap_err();
            assert!(error.contains(expected), "{mode}: {error}");
            assert!(session.get("top.x").is_err(), "{mode}");
        }
        // A reply with no vector field means no vector transport.
        let mut session = fixture_session("caps-none");
        assert_eq!(session.get_value("top.x").unwrap(), PortValue::Int(-123));
        assert!(session.get_vector("top.x").is_err());
        let mut session = fixture_session("vect-bad");
        assert!(
            session
                .get_vector("top.wide")
                .unwrap_err()
                .contains("malformed simulator vector response")
        );
        let mut session = fixture_session("vector");
        assert!(session.get_vector("top.digits").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_integer_writes_pick_set_or_setv_by_width() {
        let mut session = fixture_session("integer-writes");
        // 8 bits: `SET`. 32 bits above i32::MAX: `SETV`.
        session.set_integer("top.wide", 5).unwrap();
        session.set_integer("top.word", 0x8000_0000).unwrap();
        session.set_integer("top.word", -1).unwrap();
        for (path, value) in [("top.wide", 1_i128 << 31), ("top.word", 1 << 32)] {
            let error = session.set_integer(path, value).unwrap_err();
            assert!(error.contains("does not fit"), "{error}");
        }
        session.finish_checked().unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_too_wide_signals_are_refused_without_ending_the_session() {
        let mut session = fixture_session("integer-writes");
        let refusals = [
            session.get_vector("top.huge").map(|_| ()),
            session.get_value("top.huge").map(|_| ()),
            session.set_integer("top.huge", 1),
            session.set_vector("top.huge", &parse_vector("01")),
        ];
        for refusal in refusals {
            assert_eq!(
                refusal.unwrap_err(),
                "ERR vector signal width must be from 1 to 256 bits"
            );
        }
        session.set_integer("top.wide", 5).unwrap();
        session.finish_checked().unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_integer_writes_on_a_legacy_bridge_stay_32_bit() {
        let mut session = fixture_session("legacy");
        session.set_integer("top.x", -1).unwrap();
        let error = session.set_integer("top.x", 0x8000_0000).unwrap_err();
        assert!(error.contains("integers only"), "{error}");
        session.finish_checked().unwrap();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_sampling_reads_unknown_bits() {
        let mut source = SignalSource::Real(Box::new(XezimSimulator {
            session: fixture_session("vector"),
        }));
        assert_eq!(source.sample("top.small", 0).unwrap(), Sample::Int(-123));
        assert!(
            source
                .sample("top.other", 0)
                .unwrap_err()
                .contains("no integer value")
        );
    }

    #[test]
    fn integer_bits_extend_and_reject_by_width() {
        let bits = |value, width| integer_bits(value, width).map(|v| v.render());
        assert_eq!(bits(5, 4).unwrap(), "4'b0101");
        assert_eq!(bits(300, 8).unwrap(), "8'b00101100");
        assert_eq!(bits(1, 40).unwrap(), format!("40'b{}1", "0".repeat(39)));
        assert_eq!(bits(-2, 40).unwrap(), format!("40'b{}0", "1".repeat(39)));
        assert_eq!(bits(-1, 200).unwrap(), format!("200'b{}", "1".repeat(200)));
        assert!(bits((1 << 40) - 1, 40).is_ok());
        assert!(bits(1 << 40, 40).is_err());
        assert!(bits(-(1 << 39), 40).is_ok());
        assert!(bits(-(1 << 39) - 1, 40).is_err());
        assert!(bits(0xffff_ffff, 32).is_ok());
        assert!(bits(0x1_0000_0000, 32).is_err());
        assert!(bits(0x8000_0000, 8).is_err());
    }

    fn parse_vector(digits: &str) -> MvlVector {
        parse_vector_digits(digits).unwrap()
    }

    #[test]
    fn vector_digits_parse_and_render_all_nine_states() {
        let vector = parse_vector("01XzUwLhn");
        assert_eq!(vector.render(), "9'b01xzuwlhn");
        assert_eq!(vector.width(), 9);
        assert!(parse_vector_digits("").is_err());
        assert!(parse_vector_digits("01q").unwrap_err().contains("'q'"));
        assert!(parse_vector_digits(&"1".repeat(MAX_VECTOR_WIDTH)).is_ok());
        assert!(parse_vector_digits(&"1".repeat(MAX_VECTOR_WIDTH + 1)).is_err());
        assert_eq!(
            vector_wire_digits(&parse_vector("01xzlh")).unwrap(),
            "01xz01"
        );
        for bad in ["u", "w", "n"] {
            assert!(
                vector_wire_digits(&parse_vector(bad))
                    .unwrap_err()
                    .contains("cannot be written")
            );
        }
    }

    #[test]
    fn narrow_integers_follow_the_bridge_get_rules() {
        assert_eq!(narrow_integer(&parse_vector("0101")), Some(5));
        assert_eq!(narrow_integer(&parse_vector("1h")), Some(3));
        assert_eq!(narrow_integer(&parse_vector("01x1")), None);
        let word = |bit: char| format!("{bit}{}", "0".repeat(31));
        assert_eq!(
            narrow_integer(&parse_vector(&word('1'))),
            Some(i128::from(i32::MIN))
        );
        assert_eq!(narrow_integer(&parse_vector(&word('0'))), Some(0));
        assert_eq!(narrow_integer(&parse_vector(&"1".repeat(33))), None);
    }

    #[test]
    fn injected_vectors_read_as_integers_or_vectors() {
        let mut signals = InjectedSignals::new();
        signals
            .at_vector("t.unk", 1, parse_vector("xz01"))
            .at_vector("t.wide", 1, parse_vector(&"1".repeat(40)))
            .at_vector("t.known", 1, parse_vector("0110"))
            .at_vector("t.known", 3, parse_vector("1x10"))
            .at("t.int", 1, 9)
            .at_mvl("t.bit", 1, Mvl::X)
            .at_mvl("t.bit", 2, Mvl::H);
        let mut source = SignalSource::Injected(signals);
        assert!(source.read("t.unk", 0).unwrap_err().contains("no value"));
        assert_eq!(
            source.read("t.unk", 1).unwrap(),
            PortValue::Vector(parse_vector("xz01"))
        );
        assert_eq!(
            source.read("t.wide", 5).unwrap(),
            PortValue::Vector(parse_vector(&"1".repeat(40)))
        );
        assert_eq!(source.read("t.known", 2).unwrap(), PortValue::Int(6));
        assert_eq!(
            source.read("t.known", 3).unwrap(),
            PortValue::Vector(parse_vector("1x10"))
        );
        assert_eq!(source.read("t.int", 1).unwrap(), PortValue::Int(9));
        // A single unknown bit is a 1-bit vector; a weak one a level.
        assert_eq!(
            source.read("t.bit", 1).unwrap(),
            PortValue::Vector(parse_vector("x"))
        );
        assert_eq!(source.read("t.bit", 2).unwrap(), PortValue::Int(1));
        // Integer reads of vectors: fine when known and in range.
        assert_eq!(source.get("t.known", 2).unwrap(), 6);
        assert_eq!(source.get("t.wide", 1).unwrap_err(), GET_WIDTH_ERROR);
        let unknown = source.get("t.unk", 1).unwrap_err();
        assert!(unknown.contains("4'bxz01") && unknown.contains("no integer value"));
        assert!(source.sample("t.known", 3).is_err());
    }

    #[test]
    fn injected_vector_writes_are_recorded_from_their_cycle() {
        let mut source = SignalSource::Injected(InjectedSignals::new());
        source.set_vector("t.v", &parse_vector("x1"), 2).unwrap();
        // As on a live bridge, `l`/`h` are driven as levels, `u`/`w`/`n` and
        // another width are refused, and a later integer write replaces it.
        source.set_vector("t.v", &parse_vector("lh"), 3).unwrap();
        for refused in ["uw", "101"] {
            assert!(source.set_vector("t.v", &parse_vector(refused), 3).is_err());
        }
        assert!(source.read("t.v", 1).is_err());
        assert_eq!(
            source.read("t.v", 2).unwrap(),
            PortValue::Vector(parse_vector("x1"))
        );
        assert_eq!(source.read("t.v", 3).unwrap(), PortValue::Int(1));
        source.set("t.v", 2, 4).unwrap();
        assert_eq!(source.read("t.v", 4).unwrap(), PortValue::Int(2));
    }

    #[test]
    fn default_backends_carry_integers_only() {
        struct Plain;
        impl Simulator for Plain {
            fn load(_: &str, _: &str) -> Result<Self, String> {
                Ok(Plain)
            }
            fn name(&self) -> &'static str {
                "plain"
            }
            fn set(&mut self, _: &str, _: i64) -> Result<(), String> {
                Ok(())
            }
            fn get(&mut self, _: &str) -> Result<i128, String> {
                Ok(4)
            }
            fn run(&mut self, _: u64) -> Result<(), String> {
                Ok(())
            }
            fn finish_checked(&mut self) -> Result<(), String> {
                Ok(())
            }
        }
        let mut plain = Plain;
        assert_eq!(plain.get_value("a").unwrap(), PortValue::Int(4));
        assert!(
            plain
                .set_vector("a", &parse_vector("01"))
                .unwrap_err()
                .contains("'plain' backend carries integers only")
        );
        let mut null = NullSimulator;
        assert!(
            null.set_vector("a", &parse_vector("01"))
                .unwrap_err()
                .contains("no simulator available")
        );
        assert!(null.get_value("a").unwrap_err().contains("no simulator"));
    }

    #[test]
    fn signal_source_real_dispatches_vectors_to_the_backend() {
        use std::{cell::RefCell, rc::Rc};
        struct Vectors(Rc<RefCell<Vec<String>>>);
        impl Simulator for Vectors {
            fn load(_: &str, _: &str) -> Result<Self, String> {
                Err("test-only backend".to_owned())
            }
            fn name(&self) -> &'static str {
                "vectors-test"
            }
            fn set(&mut self, _: &str, _: i64) -> Result<(), String> {
                Ok(())
            }
            fn get(&mut self, _: &str) -> Result<i128, String> {
                Ok(0)
            }
            fn get_value(&mut self, path: &str) -> Result<PortValue, String> {
                self.0.borrow_mut().push(format!("read {path}"));
                Ok(PortValue::Vector(parse_vector("x1")))
            }
            fn set_vector(&mut self, path: &str, value: &MvlVector) -> Result<(), String> {
                self.0
                    .borrow_mut()
                    .push(format!("write {path} {}", value.render()));
                Ok(())
            }
            fn run(&mut self, _: u64) -> Result<(), String> {
                Ok(())
            }
            fn finish_checked(&mut self) -> Result<(), String> {
                Ok(())
            }
        }
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut source = SignalSource::Real(Box::new(Vectors(Rc::clone(&log))));
        assert_eq!(
            source.read("a.b", 7).unwrap(),
            PortValue::Vector(parse_vector("x1"))
        );
        source.set_vector("a.b", &parse_vector("10"), 7).unwrap();
        assert_eq!(*log.borrow(), ["read a.b", "write a.b 2'b10"]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_session_handshakes_and_validation() {
        let mut session = fixture_session("normal");
        session.set("top.values[0]", i64::from(i32::MIN)).unwrap();
        assert!(
            session
                .set("top.x", i64::from(i32::MAX) + 1)
                .unwrap_err()
                .contains("32-bit")
        );
        for path in ["", "top.x\nFINISH", "top .x", &"x".repeat(512)] {
            assert!(
                session
                    .get(path)
                    .unwrap_err()
                    .contains("invalid signal path")
            );
        }
        assert_eq!(session.get("top.values[0]").unwrap(), -123);
        session.run(0).unwrap();
        session.run(u64::MAX).unwrap();
        session.finish_checked().unwrap();
        session.finish_checked().unwrap();
        assert!(session.child.try_wait().unwrap().unwrap().success());
        assert!(session.get("top.x").unwrap_err().contains("finished"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_design_reserved_output_cannot_corrupt_protocol() {
        let mut session = fixture_session("design-reserved");
        session.set("top.values[0]", i64::from(i32::MIN)).unwrap();
        assert_eq!(session.get("top.values[0]").unwrap(), -123);
        session.run(u64::MAX).unwrap();
        session.finish_checked().unwrap();
        assert!(session.child.try_wait().unwrap().unwrap().success());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_frame_parser_is_tag_scoped_and_strict() {
        let session = fixture_session("normal");
        assert_eq!(session.framed_payload("OK").unwrap(), None);
        assert_eq!(
            session.framed_payload("E1647/1 forged-token OK").unwrap(),
            None
        );
        assert_eq!(
            session
                .framed_payload(&format!("{BRIDGE_FRAME_PROTOCOL} {} OK", session.token))
                .unwrap(),
            Some("OK")
        );
        assert!(
            session
                .framed_payload(&format!("{BRIDGE_FRAME_PROTOCOL} {}", session.token))
                .is_err()
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_run_error_does_not_wait_for_ready() {
        let mut session = fixture_session("run-error");
        let error = session.run(1).unwrap_err();
        assert_eq!(error, "ERR owned callback failure");
        assert!(session.child.try_wait().unwrap().is_some());
        assert!(session.get("top.x").unwrap_err().contains(&error));
        assert!(session.finish_checked().unwrap_err().contains(&error));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_session_startup_failures_are_bounded() {
        for (mode, message) in [
            ("startup-timeout", "timed out"),
            ("startup-eof", "closed its output"),
            ("startup-error", "ERR owned startup failure"),
            ("startup-malformed", "unexpected simulator response"),
        ] {
            let start = Instant::now();
            let error = HdlSession::spawn(fixture_command(mode), Duration::from_millis(500))
                .err()
                .unwrap();
            assert!(error.contains(message), "{mode}: {error}");
            assert!(start.elapsed() < Duration::from_secs(5), "{mode}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_response_failures_reap_the_child() {
        for (mode, message) in [
            ("get-error", "ERR owned missing signal"),
            ("get-value", "unreadable"),
            ("get-overflow", "32-bit"),
            ("get-order", "unexpected"),
            ("get-eof", "closed its output"),
            ("get-long", "line exceeds"),
            ("get-noise", "response exceeds"),
            ("get-utf8", "not UTF-8"),
            ("run-order", "unexpected"),
            ("run-malformed", "unexpected"),
            ("run-timeout", "timed out"),
            ("run-deadline", "timed out"),
        ] {
            let mut session = fixture_session(mode);
            session.timeout = Duration::from_millis(120);
            let start = Instant::now();
            let error = if mode.starts_with("run") {
                session.run(1).unwrap_err()
            } else {
                session.get("top.x").unwrap_err()
            };
            assert!(error.contains(message), "{mode}: {error}");
            assert!(session.child.try_wait().unwrap().is_some(), "{mode}");
            assert!(start.elapsed() < Duration::from_secs(5), "{mode}");
        }
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    #[test]
    fn owned_process_tree_is_cleaned_on_timeout() {
        let lock = tree_lock_path("timeout");
        let mut session = fixture_tree_session("tree-timeout", &lock);
        session.timeout = Duration::from_millis(120);
        let error = session.run(1).unwrap_err();
        assert!(error.contains("timed out"), "{error}");
        assert!(session.child.try_wait().unwrap().is_some());
        assert_descendant_lock_released(&lock);
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    #[test]
    fn owned_process_tree_is_cleaned_on_error() {
        let lock = tree_lock_path("error");
        let mut session = fixture_tree_session("tree-error", &lock);
        let error = session.get("top.missing").unwrap_err();
        assert!(error.contains("owned missing signal"), "{error}");
        assert!(session.child.try_wait().unwrap().is_some());
        assert_descendant_lock_released(&lock);
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    #[test]
    fn owned_process_tree_is_cleaned_on_drop() {
        let lock = tree_lock_path("drop");
        let session = fixture_tree_session("tree-normal", &lock);
        drop(session);
        assert_descendant_lock_released(&lock);
    }

    #[cfg(all(unix, not(target_arch = "wasm32")))]
    #[test]
    fn owned_process_tree_is_cleaned_on_checked_finish() {
        let lock = tree_lock_path("finish");
        let mut session = fixture_tree_session("tree-normal", &lock);
        session.finish_checked().unwrap();
        assert_descendant_lock_released(&lock);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn owned_finish_failures_are_bounded_and_reaped() {
        for (mode, message) in [
            ("finish-timeout", "timed out"),
            ("finish-exit-timeout", "timed out"),
            ("finish-failed", "exited with"),
            ("finish-error", "ERR owned finish failure"),
        ] {
            let mut session = fixture_session(mode);
            session.timeout = Duration::from_millis(120);
            let error = session.finish_checked().unwrap_err();
            assert!(error.contains(message), "{mode}: {error}");
            assert!(session.child.try_wait().unwrap().is_some(), "{mode}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn session_timeout_settings_are_explicit() {
        assert_eq!(session_timeout(None).unwrap(), Duration::from_secs(30));
        assert_eq!(
            session_timeout(Some("1")).unwrap(),
            Duration::from_millis(1)
        );
        assert_eq!(
            session_timeout(Some("300000")).unwrap(),
            Duration::from_secs(300)
        );
        for setting in ["0", "300001", "no", "-1", ""] {
            assert!(session_timeout(Some(setting)).is_err());
        }
        assert!(!wave_enabled(None).unwrap());
        assert!(!wave_enabled(Some("0")).unwrap());
        assert!(wave_enabled(Some("1")).unwrap());
        assert!(wave_enabled(Some("yes")).is_err());
    }

    /// The null backend is the trait-dispatch double: every drive
    /// operation reports the honest no-simulator error (the interpreter
    /// surfaces backend errors as `E0408`) under its registry name, and
    /// finishing is a no-op.
    #[test]
    fn null_simulator_reports_no_simulator_from_every_operation() {
        let mut simulator = NullSimulator;
        assert_eq!(simulator.name(), "null");
        let set_error = simulator.set("top.count", 1).unwrap_err();
        assert!(
            set_error.starts_with("no simulator available"),
            "error: {set_error}"
        );
        let get_error = simulator.get("top.count").unwrap_err();
        assert!(
            get_error.starts_with("no simulator available"),
            "error: {get_error}"
        );
        let run_error = simulator.run(10).unwrap_err();
        assert!(
            run_error.starts_with("no simulator available"),
            "error: {run_error}"
        );
        simulator.finish_checked().unwrap();
    }

    /// "Loading" the null backend fails up front: there is no simulator
    /// behind it, so an `hdl_load` resolved to it never pretends to
    /// succeed.
    #[test]
    fn null_simulator_cannot_be_loaded() {
        let Err(error) = NullSimulator::load("counter.sv", "top") else {
            panic!("the null backend must not load");
        };
        assert!(
            error.starts_with("no simulator available"),
            "error: {error}"
        );
    }

    /// The registry answers the null backend with the same up-front
    /// failure (on native and wasm32 builds alike — no simulator binary
    /// involved).
    #[test]
    fn registry_answers_the_null_backend_up_front() {
        let Err(error) = load_backend(NullSimulator::NAME, "counter.sv", "top") else {
            panic!("the null backend must not load through the registry");
        };
        assert!(
            error.starts_with("no simulator available"),
            "error: {error}"
        );
    }

    /// Unknown names answer with the registered list — `vhpi` names the
    /// well-known future third backend that is deliberately not
    /// registered.
    #[test]
    fn registry_answers_unknown_backend_names() {
        let Err(error) = load_backend("vhpi", "counter.sv", "top") else {
            panic!("'vhpi' must not resolve to a backend");
        };
        assert!(
            error.contains("unknown simulator backend 'vhpi'"),
            "error: {error}"
        );
        assert!(
            registered_backends().contains(&NullSimulator::NAME),
            "registered: {:?}",
            registered_backends()
        );
    }

    /// The dispatch the interpreter relies on: a `SignalSource::Real`
    /// holding a `Box<dyn Simulator>` surfaces the backend's errors
    /// verbatim, whatever backend is in the box (the null one here — no
    /// simulator binary needed).
    #[test]
    fn signal_source_real_dispatches_to_the_loaded_backend() {
        let mut source = SignalSource::Real(Box::new(NullSimulator));
        let get_error = source.get("top.count", 0).unwrap_err();
        assert!(
            get_error.starts_with("no simulator available"),
            "error: {get_error}"
        );
        let set_error = source.set("top.count", 1, 0).unwrap_err();
        assert!(
            set_error.starts_with("no simulator available"),
            "error: {set_error}"
        );
        let run_error = source.run(10).unwrap_err();
        assert!(
            run_error.starts_with("no simulator available"),
            "error: {run_error}"
        );
        source.finish_checked().unwrap();
    }

    /// The default backend is one of the registered ones: the xezim
    /// bridge on native targets, the null backend under wasm32 (where
    /// the xezim constructor is not compiled).
    #[test]
    fn default_backend_is_registered() {
        #[cfg(not(target_arch = "wasm32"))]
        assert_eq!(default_backend(), XezimSimulator::NAME);
        #[cfg(target_arch = "wasm32")]
        assert_eq!(default_backend(), NullSimulator::NAME);
        assert!(registered_backends().contains(&default_backend()));
    }

    /// The xezim backend keeps its registry name and stays registered on
    /// native targets (spawning needs the container, so only the name
    /// and the registration are asserted here — the protocol itself is
    /// exercised by the compose `mixed` service).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn xezim_backend_is_registered_under_its_name() {
        assert_eq!(XezimSimulator::NAME, "xezim");
        assert!(registered_backends().contains(&"xezim"));
    }
}
