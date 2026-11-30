//! What each tab uses, for the card under a tab and About's Resources: its
//! programs (the shell and everything started under it, which each OS crate
//! reads, `Platform::processes`), and Flow's own for it (its scrollback, its
//! pictures, and what they hold on the GPU). CPU is a share of one core, from
//! two readings of each program's time on the CPU about a second apart.
//! Also the TCP ports they listen on, for the address on a pane's line in
//! the tab sidebar (`Platform::listening`, `address`). Linux's `/proc` is
//! read here, so it's tested on any OS.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::time::{Duration, Instant};

/// One process, as the OS tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    /// Its memory: the Mac's footprint, the resident set elsewhere.
    pub memory: u64,
    /// Its time on the CPU so far, its own and the kernel's for it.
    pub cpu: Duration,
}

/// A tab's programs, or Flow's own process, read once, and the TCP ports
/// they listen on, where they were asked for (while the tab sidebar shows).
#[derive(Debug, Clone)]
pub struct Reading {
    pub at: Instant,
    pub processes: Vec<Process>,
    pub listening: Vec<Listening>,
}

/// A TCP socket a process listens on, as the OS tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    pub pid: u32,
    pub ip: IpAddr,
    pub port: u16,
}

/// Where a pane's programs listen, as its line in the tab sidebar says it:
/// the lowest port, and how many more there are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// `localhost` for the loopback addresses and every interface, else
    /// the address the port is bound to (IPv6 in brackets).
    pub host: String,
    pub port: u16,
    /// How many other ports they listen on.
    pub more: usize,
}

impl Address {
    /// `localhost:5173`, the words for how many more aside.
    pub fn shown(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// What opens it in the browser.
    pub fn url(&self) -> String {
        format!("http://{}:{}/", self.host, self.port)
    }
}

/// Where `listening` says a pane's programs can be reached, as its line
/// says it: each port once (bound on IPv4 and IPv6 alike, or to several
/// addresses), `localhost` where any of its addresses is a loopback one or
/// every interface, the lowest port first. None where nothing listens.
pub fn address(listening: &[Listening]) -> Option<Address> {
    let host = |ip: IpAddr| {
        let ip = ip.to_canonical();
        if ip.is_loopback() || ip.is_unspecified() {
            None
        } else {
            Some(match ip {
                IpAddr::V4(a) => a.to_string(),
                IpAddr::V6(a) => format!("[{a}]"),
            })
        }
    };
    // Each port's host: none (localhost) wins over an address.
    let mut ports: BTreeMap<u16, Option<String>> = BTreeMap::new();
    for l in listening {
        let h = host(l.ip);
        ports.entry(l.port).and_modify(|was| if h.is_none() { *was = None }).or_insert(h);
    }
    let (&port, host) = ports.iter().next()?;
    Some(Address { host: host.clone().unwrap_or_else(|| "localhost".to_string()), port, more: ports.len() - 1 })
}

/// Linux's: the TCP sockets `pids` listen on, from `proc` (`/proc`): each
/// process's descriptors that are sockets (`fd/<n>` a link to
/// `socket:[<inode>]`), matched to the rows of `net/tcp` and `net/tcp6` in
/// the listening state. A process that can't be read (another user's) is
/// passed over.
pub fn linux_listening(proc: &Path, pids: &[u32]) -> Vec<Listening> {
    let mut by_inode: HashMap<u64, (IpAddr, u16)> = HashMap::new();
    for (file, v6) in [("net/tcp", false), ("net/tcp6", true)] {
        if let Ok(text) = fs::read_to_string(proc.join(file)) {
            by_inode.extend(linux_tcp_listeners(&text, v6).into_iter().map(|(inode, ip, port)| (inode, (ip, port))));
        }
    }
    if by_inode.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for &pid in pids {
        let Ok(fds) = fs::read_dir(proc.join(pid.to_string()).join("fd")) else { continue };
        for fd in fds.flatten() {
            let Some(inode) = fs::read_link(fd.path()).ok().and_then(|t| socket_inode(&t.to_string_lossy())) else { continue };
            if let Some(&(ip, port)) = by_inode.get(&inode) {
                found.push(Listening { pid, ip, port });
            }
        }
    }
    found
}

/// A descriptor's link, `socket:[12345]`: its inode.
fn socket_inode(link: &str) -> Option<u64> {
    link.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()
}

/// The rows of `/proc/net/tcp` (or `tcp6`, `v6`) in the listening state
/// (`0A`): each one's inode, address and port. The kernel writes an
/// address as hex 32-bit words, each as the machine holds it (so a
/// little-endian one writes 127.0.0.1 as `0100007F`), and the port as hex
/// in the usual order.
fn linux_tcp_listeners(text: &str, v6: bool) -> Vec<(u64, IpAddr, u16)> {
    let word = |hex: &str| u32::from_str_radix(hex, 16).ok().map(u32::to_ne_bytes);
    text.lines()
        .skip(1)
        .filter_map(|row| {
            let fields: Vec<&str> = row.split_whitespace().collect();
            if fields.get(3) != Some(&"0A") {
                return None;
            }
            let (addr, port) = fields.get(1)?.split_once(':')?;
            let ip = match (v6, addr.len()) {
                (false, 8) => IpAddr::V4(Ipv4Addr::from(word(addr)?)),
                (true, 32) => {
                    let mut bytes = [0u8; 16];
                    for k in 0..4 {
                        bytes[k * 4..k * 4 + 4].copy_from_slice(&word(addr.get(k * 8..k * 8 + 8)?)?);
                    }
                    IpAddr::V6(Ipv6Addr::from(bytes))
                }
                _ => return None,
            };
            Some((fields.get(9)?.parse().ok()?, ip, u16::from_str_radix(port, 16).ok()?))
        })
        .collect()
}

/// What a tab's programs use, from two readings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Programs {
    /// The shell and everything under it.
    pub count: usize,
    pub memory: u64,
    /// Shares of one core: 1.0 is a whole core.
    pub cpu: f32,
    /// The program under the shell working hardest, or the largest when
    /// none is working; none with only the shell.
    pub busiest: Option<String>,
}

/// What `now` says the programs use, their CPU from what each did since
/// `before`: a program that wasn't there then counts from now on.
pub fn programs(before: Option<&Reading>, now: &Reading, shell: u32) -> Programs {
    let then: HashMap<u32, Duration> = before.map(|b| b.processes.iter().map(|p| (p.pid, p.cpu)).collect()).unwrap_or_default();
    let wall = before.map(|b| now.at.saturating_duration_since(b.at).as_secs_f32()).unwrap_or(0.0);
    let share = |p: &Process| match then.get(&p.pid) {
        Some(was) if wall > 0.0 => p.cpu.saturating_sub(*was).as_secs_f32() / wall,
        _ => 0.0,
    };
    let busiest = now
        .processes
        .iter()
        .filter(|p| p.pid != shell)
        .map(|p| (share(p), p))
        .max_by(|(a, p), (b, q)| a.total_cmp(b).then(p.memory.cmp(&q.memory)))
        .map(|(_, p)| p.name.clone());
    Programs {
        count: now.processes.len(),
        memory: now.processes.iter().map(|p| p.memory).sum(),
        cpu: now.processes.iter().map(share).sum(),
        busiest,
    }
}

/// Linux's: `root` and every process under it, from `proc` (`/proc`), with
/// the system's page size in bytes and its clock's ticks a second.
pub fn linux(proc: &Path, root: u32, page: u64, ticks: u64) -> Vec<Process> {
    let Ok(entries) = fs::read_dir(proc) else { return Vec::new() };
    let all: Vec<Process> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter_map(|pid| linux_stat(&fs::read_to_string(proc.join(pid.to_string()).join("stat")).ok()?, page, ticks))
        .collect();
    under(all, root)
}

/// `root` and its descendants among `all`, `root` first.
pub fn under(all: Vec<Process>, root: u32) -> Vec<Process> {
    let mut kids: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, p) in all.iter().enumerate() {
        kids.entry(p.parent).or_default().push(i);
    }
    let Some(top) = all.iter().position(|p| p.pid == root) else { return Vec::new() };
    let mut order = vec![top];
    let mut i = 0;
    while i < order.len() {
        let pid = all[order[i]].pid;
        // A process can't be its own parent, but pid 0's children (the
        // first processes) say 0.
        order.extend(kids.get(&pid).into_iter().flatten().filter(|&&k| all[k].pid != pid));
        i += 1;
    }
    let mut all: Vec<Option<Process>> = all.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| all[i].take()).collect()
}

/// One `/proc/<pid>/stat`: `pid (name) state ppid … utime stime … rss …`,
/// the name in brackets and able to hold anything, spaces and brackets too.
fn linux_stat(stat: &str, page: u64, ticks: u64) -> Option<Process> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    let pid = stat[..open].trim().parse().ok()?;
    let name = stat[open + 1..close].to_string();
    // After the name: state (field 3), ppid (4), … utime (14), stime (15),
    // … rss (24), counted from 1 with the pid.
    let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    let field = |n: usize| rest.get(n - 3).and_then(|v| v.parse::<u64>().ok());
    let time = field(14)? + field(15)?;
    Some(Process {
        pid,
        parent: field(4)? as u32,
        name,
        memory: field(24)? * page,
        cpu: Duration::from_secs_f64(time as f64 / ticks.max(1) as f64),
    })
}

/// This Linux's: `/proc`, with its page size and clock ticks.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn linux_live(root: u32) -> Vec<Process> {
    // SAFETY: sysconf only reads the system's settings.
    let (page, ticks) = unsafe { (libc::sysconf(libc::_SC_PAGESIZE), libc::sysconf(libc::_SC_CLK_TCK)) };
    linux(Path::new("/proc"), root, page.max(1) as u64, ticks.max(1) as u64)
}

/// This Linux's: what `pids` listen on, from `/proc`.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn linux_listening_live(pids: &[u32]) -> Vec<Listening> {
    linux_listening(Path::new("/proc"), pids)
}

/// Bytes as people read them: "812 KB", "142 MB", "1.4 GB".
pub fn bytes(n: u64) -> String {
    const K: f64 = 1024.0;
    let n = n as f64;
    if n < K * K {
        format!("{:.0} KB", (n / K).ceil())
    } else if n < K * K * K {
        format!("{:.0} MB", n / K / K)
    } else {
        format!("{:.1} GB", n / K / K / K)
    }
}

/// A share of a core as a percent: "0%", "12%", "230%" for more than one.
pub fn percent(share: f32) -> String {
    format!("{:.0}%", (share * 100.0).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, name: &str, memory: u64, cpu_ms: u64) -> Process {
        Process { pid, parent, name: name.into(), memory, cpu: Duration::from_millis(cpu_ms) }
    }

    #[test]
    fn a_tabs_programs_are_its_shell_and_everything_under_it() {
        let all = vec![p(1, 0, "launchd", 9, 0), p(40, 1, "flow", 9, 0), p(41, 40, "zsh", 3, 0), p(50, 41, "vim", 7, 0), p(51, 50, "rg", 2, 0), p(60, 40, "bash", 4, 0)];
        let pids: Vec<u32> = under(all.clone(), 41).iter().map(|p| p.pid).collect();
        assert_eq!(pids, [41, 50, 51]);
        assert!(under(all, 99).is_empty(), "a shell that's gone");
    }

    #[test]
    fn cpu_is_what_each_program_did_since_the_last_reading() {
        let t0 = Instant::now();
        let before = Reading { at: t0, processes: vec![p(41, 1, "zsh", 3 << 20, 100), p(50, 41, "vim", 7 << 20, 1000)], listening: Vec::new() };
        // A second on: vim worked half of it, a new rg counts from now.
        let now = Reading { at: t0 + Duration::from_secs(1), processes: vec![p(41, 1, "zsh", 3 << 20, 100), p(50, 41, "vim", 8 << 20, 1500), p(51, 50, "rg", 1 << 20, 900)], listening: Vec::new() };
        let use_ = programs(Some(&before), &now, 41);
        assert_eq!((use_.count, use_.memory), (3, 12 << 20));
        assert!((use_.cpu - 0.5).abs() < 0.01, "{}", use_.cpu);
        assert_eq!(use_.busiest.as_deref(), Some("vim"));
        // At the first reading nothing has a share yet; the largest is named.
        let first = programs(None, &now, 41);
        assert_eq!((first.cpu, first.busiest.as_deref()), (0.0, Some("vim")));
        // The shell alone names none.
        let alone = Reading { at: t0, processes: vec![p(41, 1, "zsh", 3, 0)], listening: Vec::new() };
        assert_eq!(programs(None, &alone, 41).busiest, None);
    }

    #[test]
    fn linuxs_proc_is_read_with_names_that_hold_anything() {
        let dir = std::env::temp_dir().join(format!("flow-proc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let stat = |pid: u32, rest: &str| {
            fs::create_dir_all(dir.join(pid.to_string())).unwrap();
            fs::write(dir.join(pid.to_string()).join("stat"), format!("{pid} {rest}\n")).unwrap();
        };
        // pid (comm) state ppid pgrp session tty tpgid flags minflt cminflt
        // majflt cmajflt utime stime cutime cstime priority nice threads
        // itrealvalue starttime vsize rss …
        stat(41, "(bash) S 40 41 41 34816 50 4194304 1 0 0 0 30 20 0 0 20 0 1 0 100 9000000 1000 0");
        stat(50, "(my (odd) prog) R 41 50 41 34816 50 4194304 1 0 0 0 250 50 0 0 20 0 1 0 200 9000000 2000 0");
        stat(60, "(sshd) S 1 60 60 0 -1 4194304 1 0 0 0 1 1 0 0 20 0 1 0 50 9000000 300 0");
        fs::create_dir_all(dir.join("self")).unwrap();
        let found = linux(&dir, 41, 4096, 100);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].name.as_str(), found[0].memory, found[0].cpu), ("bash", 1000 * 4096, Duration::from_millis(500)));
        assert_eq!((found[1].name.as_str(), found[1].parent, found[1].cpu), ("my (odd) prog", 41, Duration::from_secs(3)));
    }

    #[test]
    fn a_panes_address_is_its_lowest_port_by_the_name_people_reach_it_by() {
        let l = |ip: &str, port: u16| Listening { pid: 7, ip: ip.parse().unwrap(), port };
        assert_eq!(address(&[]), None);
        let a = address(&[l("127.0.0.1", 5173)]).unwrap();
        assert_eq!((a.shown(), a.more, a.url()), ("localhost:5173".to_string(), 0, "http://localhost:5173/".to_string()));
        // Every interface, IPv6's loopback and a mapped IPv4 one are reached
        // as localhost.
        for ip in ["0.0.0.0", "::", "::1", "::ffff:127.0.0.1"] {
            assert_eq!(address(&[l(ip, 80)]).unwrap().host, "localhost", "{ip}");
        }
        // Another address is itself, IPv6's in brackets.
        assert_eq!(address(&[l("192.168.1.20", 8080)]).unwrap().shown(), "192.168.1.20:8080");
        assert_eq!(address(&[l("fe80::1", 8080)]).unwrap().shown(), "[fe80::1]:8080");
        // A port on both families, or on an address and every interface,
        // counts once, as localhost; the lowest first, the rest counted.
        let a = address(&[l("::1", 5173), l("127.0.0.1", 5173), l("192.168.1.20", 3000), l("0.0.0.0", 3000), l("127.0.0.1", 24678)]).unwrap();
        assert_eq!((a.shown(), a.more), ("localhost:3000".to_string(), 2));
    }

    /// As a little-endian machine's kernel writes the addresses.
    #[cfg(all(unix, target_endian = "little"))]
    #[test]
    fn linuxs_listening_sockets_are_matched_to_each_process_by_inode() {
        let dir = std::env::temp_dir().join(format!("flow-proc-net-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("net")).unwrap();
        let header = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
        let row = |sl: u32, local: &str, remote: &str, st: &str, inode: u64| format!("{sl:4}: {local} {remote} {st} 00000000:00000000 00:00000000 00000000  1000        0 {inode} 1 0000000000000000 100 0 0 10 0\n");
        // 127.0.0.1:5173 and 0.0.0.0:3000 listening, a connection to 5173
        // (state 01), and another process's 8080.
        let tcp = [row(0, "0100007F:1435", "00000000:0000", "0A", 111), row(1, "00000000:0BB8", "00000000:0000", "0A", 112), row(2, "0100007F:1435", "0100007F:D4F2", "01", 113), row(3, "0100007F:1F90", "00000000:0000", "0A", 114)];
        fs::write(dir.join("net/tcp"), format!("{header}{}", tcp.concat())).unwrap();
        // [::1]:5173.
        fs::write(dir.join("net/tcp6"), format!("{header}{}", row(0, "00000000000000000000000001000000:1435", "00000000000000000000000000000000:0000", "0A", 115))).unwrap();
        let fd = |pid: u32, n: u32, target: &str| {
            fs::create_dir_all(dir.join(format!("{pid}/fd"))).unwrap();
            std::os::unix::fs::symlink(target, dir.join(format!("{pid}/fd/{n}"))).unwrap();
        };
        fd(41, 0, "/dev/pts/3");
        fd(50, 3, "socket:[111]");
        fd(50, 4, "socket:[113]");
        fd(50, 5, "socket:[115]");
        fd(51, 7, "socket:[112]");
        fd(90, 3, "socket:[114]");
        let mut found = linux_listening(&dir, &[41, 50, 51]);
        let _ = fs::remove_dir_all(&dir);
        found.sort_by_key(|l| (l.pid, l.port, l.ip.is_ipv6()));
        let at = |pid: u32, ip: &str, port: u16| Listening { pid, ip: ip.parse().unwrap(), port };
        assert_eq!(found, [at(50, "127.0.0.1", 5173), at(50, "::1", 5173), at(51, "0.0.0.0", 3000)]);
    }

    #[test]
    fn sizes_and_shares_read_as_people_write_them() {
        assert_eq!(bytes(812 * 1024), "812 KB");
        assert_eq!(bytes(142 << 20), "142 MB");
        assert_eq!(bytes(1503 << 20), "1.5 GB");
        assert_eq!((percent(0.0), percent(0.123), percent(2.3)), ("0%".to_string(), "12%".to_string(), "230%".to_string()));
    }
}
