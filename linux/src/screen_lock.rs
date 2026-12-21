//! Whether the screen is locked, for voice mode, which stops then
//! (`docs/design/voice-mode.md`, "When it stops on its own"): logind's word
//! on this user's session, its `LockedHint`, which GNOME's and KDE's lock
//! screens set as they lock and clear as they unlock. Asked of the session
//! `auto` names, the caller's own, or where Flow runs in an app's scope
//! outside any session, as it does started from GNOME's launcher, the
//! user's display session.
//!
//! Flow has no D-Bus library of its own, so the system's tools ask, as
//! `notify.rs` and `reveal` do: `busctl` (systemd's), else `gdbus` (GLib's,
//! where elogind stands in for logind and there's no busctl), else
//! `dbus-send`. Voice mode reads the lock once a second from the window's
//! thread, which must never wait on a process, so a thread of its own asks
//! once a second while it's being read, and the read gives what it last
//! found. Once nothing has read it for `IDLE`, the thread ends, forgetting
//! what it found, and the next read starts it again.

use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often the thread asks, while the lock is being read.
const EVERY: Duration = Duration::from_secs(1);

/// How long the thread goes on with nothing reading what it found: voice
/// mode reads it each second, so this is well past its last read.
const IDLE: Duration = Duration::from_secs(5);

/// The session's property, and the object `auto` names.
const SESSION: &str = "/org/freedesktop/login1/session/auto";
const INTERFACE: &str = "org.freedesktop.login1.Session";
const PROPERTY: &str = "LockedHint";

/// What the thread last found, and when it was last read.
struct Watch {
    /// The lock as last found: none before the first answer, or where no
    /// tool could ask.
    locked: Option<bool>,
    /// When `screen_locked` was last called.
    read_at: Instant,
    /// Whether the thread is asking.
    asking: bool,
}

static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

/// Whether the screen is locked, as logind last said; none where it hasn't
/// said yet or can't be asked. Starts the thread that asks, where it isn't
/// running.
pub fn screen_locked() -> Option<bool> {
    let mut watch = WATCH.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = Instant::now();
    let watch = watch.get_or_insert(Watch { locked: None, read_at: now, asking: false });
    watch.read_at = now;
    if !watch.asking {
        let started = std::thread::Builder::new().name("flow-screen-lock".into()).spawn(ask_while_read);
        match started {
            Ok(_) => watch.asking = true,
            Err(err) => log::warn!("can't watch the screen's lock: {err}"),
        }
    }
    watch.locked
}

/// The thread: asks logind once each `EVERY` until nothing has read the
/// answer for `IDLE`.
fn ask_while_read() {
    loop {
        let locked = ask();
        let mut guard = WATCH.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(watch) = guard.as_mut() else { return };
        if watch.read_at.elapsed() >= IDLE {
            watch.locked = None;
            watch.asking = false;
            return;
        }
        watch.locked = locked;
        // Not held while it sleeps, so a read never waits for it.
        drop(guard);
        std::thread::sleep(EVERY);
    }
}

/// logind's `LockedHint` for the session, from the first tool there that
/// answers; none where none does.
fn ask() -> Option<bool> {
    let busctl = ["--system", "--timeout=1", "get-property", "org.freedesktop.login1", SESSION, INTERFACE, PROPERTY];
    let gdbus = ["call", "--system", "--timeout", "1", "--dest", "org.freedesktop.login1", "--object-path", SESSION, "--method", "org.freedesktop.DBus.Properties.Get", INTERFACE, PROPERTY];
    let dbus_send = [
        "--system",
        "--print-reply",
        "--reply-timeout=1000",
        "--dest=org.freedesktop.login1",
        SESSION,
        "org.freedesktop.DBus.Properties.Get",
        "string:org.freedesktop.login1.Session",
        "string:LockedHint",
    ];
    answer("busctl", &busctl).or_else(|| answer("gdbus", &gdbus)).or_else(|| answer("dbus-send", &dbus_send))
}

/// What `program` run with `args` says of the lock; none where it isn't
/// there, fails, or says something else.
fn answer(program: &str, args: &[&str]) -> Option<bool> {
    let output = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !output.status.success() {
        return None;
    }
    locked_in(&String::from_utf8_lossy(&output.stdout))
}

/// A boolean property as each tool prints it: `busctl get-property`'s
/// `b true`, `gdbus call`'s `(<true>,)`, and `dbus-send --print-reply`'s
/// last line, `variant boolean true`. Anything else is none.
fn locked_in(text: &str) -> Option<bool> {
    let said = |word: &str| match word {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    };
    let text = text.trim();
    if let Some(word) = text.strip_prefix("b ") {
        return said(word.trim());
    }
    if let Some(word) = text.strip_prefix("(<").and_then(|rest| rest.strip_suffix(">,)")) {
        return said(word);
    }
    let last: Vec<&str> = text.lines().last()?.split_whitespace().collect();
    match last.as_slice() {
        ["variant", "boolean", word] => said(word),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_read_as_busctl_gdbus_and_dbus_send_print_it() {
        assert_eq!(locked_in("b true\n"), Some(true));
        assert_eq!(locked_in("b false\n"), Some(false));
        assert_eq!(locked_in("(<true>,)\n"), Some(true));
        assert_eq!(locked_in("(<false>,)\n"), Some(false));
        let dbus_send = "method return time=1797817714.300571 sender=:1.7 -> destination=:1.2554 serial=2851 reply_serial=2\n   variant       boolean true\n";
        assert_eq!(locked_in(dbus_send), Some(true));
        assert_eq!(locked_in(&dbus_send.replace("true", "false")), Some(false));
    }

    #[test]
    fn anything_else_says_nothing_of_the_lock() {
        for text in ["", "\n", "b yes", "s \"true\"", "(<'true'>,)", "true", "variant string true", "b true false", "   variant       boolean"] {
            assert_eq!(locked_in(text), None, "{text:?}");
        }
    }
}
