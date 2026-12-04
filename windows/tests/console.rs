//! A tab closed takes ConPTY's console with it. Each tab's shell runs on a
//! console of its own (conhost, a child of Flow beside the shell), which
//! lives until the pseudoconsole is closed, not just until the shell ends.
//! The reader thread held the pty, which on Windows is the pseudoconsole,
//! and waited for output that ended only once it was closed: so every tab
//! closed (several at once as a window closes) kept its console and its
//! reader until Flow quit. In a test binary of its own, since it counts
//! this process's consoles, which other tests' shells would add to.
#![cfg(windows)]

use std::time::{Duration, Instant};

use flow_core::session::{GridSize, Session, Waker};
use flow_core::Platform;

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The consoles this process runs, as Flow runs one for each pane.
fn consoles() -> Vec<u32> {
    let me = std::process::id();
    flow_windows::PLATFORM
        .processes(me)
        .into_iter()
        .filter(|p| p.parent == me && p.name.eq_ignore_ascii_case("conhost"))
        .map(|p| p.pid)
        .collect()
}

#[test]
fn a_closed_tabs_console_ends_with_it_in_every_shell() {
    let dir = std::env::temp_dir().join(format!("flow-console-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The tabs' panes keep their folders in an apps' folder of the test's
    // own, never the user's.
    flow_core::apps::first::set_root(dir.join("apps"));
    let busybox = flow_windows::bundled_busybox().expect("windows/third_party/busybox/busybox64u.exe");
    for (n, profile) in flow_windows::PLATFORM.shells().into_iter().chain([busybox]).enumerate() {
        let label = profile.label.clone();
        let before = consoles();
        let session = Session::spawn(40 + n as u32, profile, GridSize { cols: 100, rows: 20 }, (9.0, 18.0), 2000, Some(dir.clone()), Waker::from_fn(|_| {}))
            .unwrap_or_else(|e| panic!("{label}: {e:#}"));
        wait_for(&format!("{label} prompt"), || {
            let st = session.state.lock();
            st.integrated && st.at_prompt
        });
        let own: Vec<u32> = consoles().into_iter().filter(|c| !before.contains(c)).collect();
        assert_eq!(own.len(), 1, "{label}: one console for the tab, not {own:?}");
        drop(session);
        wait_for(&format!("{label}'s console to end with its tab"), || !consoles().contains(&own[0]));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
