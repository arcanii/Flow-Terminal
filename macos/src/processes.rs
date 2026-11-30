//! A tab's programs on the Mac, for what each tab uses: the shell and every
//! process under it, found by parent through libproc (`proc_listpids`), each
//! one's memory footprint (as Activity Monitor shows it) and time on the CPU
//! from `proc_pid_rusage`, and its name from `proc_name`. And the TCP ports
//! they listen on, for the address on a pane's line in the tab sidebar:
//! each one's sockets (`proc_pidinfo`'s list of descriptors), each read
//! with `proc_pidfdinfo` into `struct socket_fdinfo`.

use std::ffi::{c_int, c_void};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use flow_core::resources::{Listening, Process};

/// `proc_listpids`: the processes whose parent is the one given.
const PROC_PPID_ONLY: u32 = 6;
const RUSAGE_INFO_V2: c_int = 2;

/// `struct rusage_info_v2` from `<sys/resource.h>`; its times are in the
/// Mach clock's ticks (`mach_timebase_info`).
#[repr(C)]
#[derive(Default)]
struct RusageInfoV2 {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    pkg_idle_wkups: u64,
    interrupt_wkups: u64,
    pageins: u64,
    wired_size: u64,
    resident_size: u64,
    phys_footprint: u64,
    proc_start_abstime: u64,
    proc_exit_abstime: u64,
    child_user_time: u64,
    child_system_time: u64,
    child_pkg_idle_wkups: u64,
    child_interrupt_wkups: u64,
    child_pageins: u64,
    child_elapsed_abstime: u64,
    diskio_bytesread: u64,
    diskio_byteswritten: u64,
}

#[repr(C)]
#[derive(Default)]
struct Timebase {
    numer: u32,
    denom: u32,
}

extern "C" {
    fn proc_listpids(kind: u32, info: u32, buffer: *mut c_void, size: c_int) -> c_int;
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut RusageInfoV2) -> c_int;
    fn proc_name(pid: c_int, buffer: *mut c_void, size: u32) -> c_int;
    fn mach_timebase_info(info: *mut Timebase) -> c_int;
}

/// `proc_pidfdinfo`: a socket's `struct socket_fdinfo`.
const PROC_PIDFDSOCKETINFO: c_int = 3;
/// `socket_info`'s `soi_kind` for a TCP socket, whose `soi_proto` is a
/// `tcp_sockinfo`.
const SOCKINFO_TCP: c_int = 2;
/// `tcp_sockinfo`'s `tcpsi_state` for one listening.
const TSI_S_LISTEN: c_int = 1;
/// `in_sockinfo`'s `insi_vflag`: IPv4, IPv6.
const INI_IPV4: u8 = 0x1;
const INI_IPV6: u8 = 0x2;

// `struct socket_fdinfo` and what it holds, from `<sys/proc_info.h>`, as
// far as a listening TCP socket's address needs: 792 bytes, which a test
// holds it to, as `proc_pidfdinfo` answers with no fewer.

/// `struct proc_fileinfo`.
#[repr(C)]
#[derive(Clone, Copy)]
struct ProcFileInfo {
    fi_openflags: u32,
    fi_status: u32,
    fi_offset: i64,
    fi_type: i32,
    fi_guardflags: u32,
}

/// `struct vinfo_stat`: its eight times (access, change and the like, each
/// seconds then nanoseconds) as one array.
#[repr(C)]
#[derive(Clone, Copy)]
struct VinfoStat {
    vst_dev: u32,
    vst_mode: u16,
    vst_nlink: u16,
    vst_ino: u64,
    vst_uid: u32,
    vst_gid: u32,
    vst_times: [i64; 8],
    vst_size: i64,
    vst_blocks: i64,
    vst_blksize: i32,
    vst_flags: u32,
    vst_gen: u32,
    vst_rdev: u32,
    vst_qspare: [i64; 2],
}

/// `struct sockbuf_info`.
#[repr(C)]
#[derive(Clone, Copy)]
struct SockbufInfo {
    sbi_cc: u32,
    sbi_hiwat: u32,
    sbi_mbcnt: u32,
    sbi_mbmax: u32,
    sbi_lowat: u32,
    sbi_flags: i16,
    sbi_timeo: i16,
}

/// `struct in_sockinfo`: the ports in network order, the addresses an
/// `in4in6_addr` (an IPv4 one in its last four bytes) or an `in6_addr`, as
/// `insi_vflag` says.
#[repr(C)]
#[derive(Clone, Copy)]
struct InSockInfo {
    insi_fport: c_int,
    insi_lport: c_int,
    insi_gencnt: u64,
    insi_flags: u32,
    insi_flow: u32,
    insi_vflag: u8,
    insi_ip_ttl: u8,
    rfu_1: u32,
    insi_faddr: [u8; 16],
    insi_laddr: [u8; 16],
    insi_v4: u8,
    insi_v6: InSockV6,
}

/// `in_sockinfo`'s `insi_v6`.
#[repr(C)]
#[derive(Clone, Copy)]
struct InSockV6 {
    in6_hlim: u8,
    in6_cksum: c_int,
    in6_ifindex: u16,
    in6_hops: i16,
}

/// `struct tcp_sockinfo`.
#[repr(C)]
#[derive(Clone, Copy)]
struct TcpSockInfo {
    tcpsi_ini: InSockInfo,
    tcpsi_state: c_int,
    tcpsi_timer: [c_int; 4],
    tcpsi_mss: c_int,
    tcpsi_flags: u32,
    rfu_1: u32,
    tcpsi_tp: u64,
}

/// `struct socket_info`: `soi_proto`, a union whose largest member (a Unix
/// socket's, with two addresses) is 528 bytes, as words, read as a
/// `tcp_sockinfo` where `soi_kind` says it is one.
#[repr(C)]
#[derive(Clone, Copy)]
struct SocketInfo {
    soi_stat: VinfoStat,
    soi_so: u64,
    soi_pcb: u64,
    soi_type: c_int,
    soi_protocol: c_int,
    soi_family: c_int,
    soi_options: i16,
    soi_linger: i16,
    soi_state: i16,
    soi_qlen: i16,
    soi_incqlen: i16,
    soi_qlimit: i16,
    soi_timeo: i16,
    soi_error: u16,
    soi_oobmark: u32,
    soi_rcv: SockbufInfo,
    soi_snd: SockbufInfo,
    soi_kind: c_int,
    rfu_1: u32,
    soi_proto: [u64; 66],
}

/// `struct socket_fdinfo`.
#[repr(C)]
#[derive(Clone, Copy)]
struct SocketFdInfo {
    pfi: ProcFileInfo,
    psi: SocketInfo,
}

/// The TCP sockets `pids` listen on: each one's descriptors that are
/// sockets, read as `socket_fdinfo`, the TCP ones in the listening state.
/// A process gone, or another user's, which libproc won't read, has none.
pub fn listening(pids: &[u32]) -> Vec<Listening> {
    let mut found = Vec::new();
    for &pid in pids {
        for fd in socket_fds(pid) {
            let Some(info) = socket_info(pid, fd) else { continue };
            if info.psi.soi_kind != SOCKINFO_TCP {
                continue;
            }
            // SAFETY: soi_kind says the union holds a tcp_sockinfo, which
            // fits in it, and the words it's held in are aligned for it.
            let tcp: TcpSockInfo = unsafe { std::ptr::read(info.psi.soi_proto.as_ptr().cast()) };
            if tcp.tcpsi_state != TSI_S_LISTEN {
                continue;
            }
            let ini = tcp.tcpsi_ini;
            let a = ini.insi_laddr;
            let ip = if ini.insi_vflag & INI_IPV6 != 0 {
                IpAddr::V6(Ipv6Addr::from(a))
            } else if ini.insi_vflag & INI_IPV4 != 0 {
                IpAddr::V4(Ipv4Addr::new(a[12], a[13], a[14], a[15]))
            } else {
                continue;
            };
            // The port in network order, in the int's low 16 bits.
            found.push(Listening { pid, ip, port: u16::from_be(ini.insi_lport as u16) });
        }
    }
    found
}

/// Process `pid`'s descriptors that are sockets.
fn socket_fds(pid: u32) -> Vec<c_int> {
    let each = std::mem::size_of::<libc::proc_fdinfo>();
    // SAFETY: with no buffer, it says how many bytes the list takes.
    let need = unsafe { libc::proc_pidinfo(pid as c_int, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
    if need <= 0 {
        return Vec::new();
    }
    // Room for a few opened meanwhile.
    let mut fds: Vec<libc::proc_fdinfo> = Vec::with_capacity(need as usize / each + 16);
    let size = (fds.capacity() * each) as c_int;
    // SAFETY: writes at most `size` bytes, the vector's room, then says how
    // many it wrote, whole entries.
    let got = unsafe { libc::proc_pidinfo(pid as c_int, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), size) };
    if got <= 0 {
        return Vec::new();
    }
    // SAFETY: `got` bytes, at most the room, were written as entries.
    unsafe { fds.set_len((got as usize / each).min(fds.capacity())) };
    fds.iter().filter(|f| f.proc_fdtype == libc::PROX_FDTYPE_SOCKET as u32).map(|f| f.proc_fd).collect()
}

/// Socket `fd` of process `pid`, whole, or none.
fn socket_info(pid: u32, fd: c_int) -> Option<SocketFdInfo> {
    let size = std::mem::size_of::<SocketFdInfo>() as c_int;
    let mut info = std::mem::MaybeUninit::<SocketFdInfo>::zeroed();
    // SAFETY: writes at most `size` bytes into the struct.
    let got = unsafe { libc::proc_pidfdinfo(pid as c_int, fd, PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), size) };
    // SAFETY: zeroed is a valid SocketFdInfo (integers and arrays alone),
    // and it's taken only where libproc filled it whole.
    (got == size).then(|| unsafe { info.assume_init() })
}

/// Process `root` and every one under it, `root` first; empty if it's gone.
pub fn processes(root: u32) -> Vec<Process> {
    let mut timebase = Timebase::default();
    // SAFETY: fills one struct.
    if unsafe { mach_timebase_info(&mut timebase) } != 0 || timebase.denom == 0 {
        timebase = Timebase { numer: 1, denom: 1 };
    }
    let mut found = Vec::new();
    let mut next = vec![(root, 0)];
    while let Some((pid, parent)) = next.pop() {
        let Some(process) = process(pid, parent, &timebase) else { continue };
        next.extend(children(pid).into_iter().map(|kid| (kid, pid)));
        found.push(process);
        // A runaway fork can't keep this going without end.
        if found.len() >= 4096 {
            break;
        }
    }
    found
}

fn process(pid: u32, parent: u32, timebase: &Timebase) -> Option<Process> {
    let mut info = RusageInfoV2::default();
    // SAFETY: fills one rusage_info_v2, which flavor 2 asks for.
    if unsafe { proc_pid_rusage(pid as c_int, RUSAGE_INFO_V2, &mut info) } != 0 {
        return None;
    }
    let ticks = info.user_time.saturating_add(info.system_time);
    let nanos = ticks as u128 * timebase.numer as u128 / timebase.denom as u128;
    let mut name = [0u8; 256];
    // SAFETY: writes at most `name.len()` bytes into it.
    let n = unsafe { proc_name(pid as c_int, name.as_mut_ptr().cast(), name.len() as u32) };
    let name = String::from_utf8_lossy(&name[..n.clamp(0, name.len() as c_int) as usize]).into_owned();
    Some(Process { pid, parent, name, memory: info.phys_footprint, cpu: Duration::from_nanos(nanos.min(u64::MAX as u128) as u64) })
}

/// The processes whose parent is `pid`.
fn children(pid: u32) -> Vec<u32> {
    let mut pids = vec![0 as c_int; 64];
    loop {
        let size = (pids.len() * std::mem::size_of::<c_int>()) as c_int;
        // SAFETY: writes at most `size` bytes into `pids`.
        let got = unsafe { proc_listpids(PROC_PPID_ONLY, pid, pids.as_mut_ptr().cast(), size) };
        if got <= 0 {
            return Vec::new();
        }
        // Filled: there may be more than room for them.
        if got >= size && pids.len() < 1 << 16 {
            pids.resize(pids.len() * 4, 0);
            continue;
        }
        let n = got as usize / std::mem::size_of::<c_int>();
        return pids[..n].iter().filter(|&&p| p > 0 && p as u32 != pid).map(|&p| p as u32).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_and_a_child_it_started_are_found_with_their_use() {
        let mut child = std::process::Command::new("sleep").arg("2").spawn().unwrap();
        let me = std::process::id();
        // Spin a little, so this process has time on the CPU to show.
        let until = std::time::Instant::now() + Duration::from_millis(30);
        while std::time::Instant::now() < until {
            std::hint::black_box(0u64.wrapping_add(1));
        }
        let found = processes(me);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(found.first().map(|p| p.pid), Some(me));
        assert!(found[0].memory > 1 << 20 && found[0].cpu >= Duration::from_millis(10), "{:?}", found[0]);
        let sleep = found.iter().find(|p| p.pid == child.id()).expect("the child");
        assert_eq!((sleep.name.as_str(), sleep.parent), ("sleep", me));
        assert!(processes(u32::MAX - 7).is_empty(), "no such process");
    }

    #[test]
    fn socket_fdinfo_is_as_large_as_libproc_writes_it() {
        assert_eq!(std::mem::size_of::<InSockInfo>(), 80);
        assert_eq!(std::mem::size_of::<TcpSockInfo>(), 120);
        assert_eq!(std::mem::size_of::<SocketInfo>(), 768);
        assert_eq!(std::mem::size_of::<SocketFdInfo>(), 792);
    }

    #[test]
    fn the_ports_this_process_listens_on_are_found_with_their_addresses() {
        let four = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let six = std::net::TcpListener::bind("[::1]:0").unwrap();
        // A connection made isn't one listening.
        let _out = std::net::TcpStream::connect(four.local_addr().unwrap()).unwrap();
        let found = listening(&[std::process::id()]);
        let me = std::process::id();
        let four_port = four.local_addr().unwrap().port();
        let six_port = six.local_addr().unwrap().port();
        assert!(found.contains(&Listening { pid: me, ip: IpAddr::V4(Ipv4Addr::LOCALHOST), port: four_port }), "{found:?}");
        assert!(found.contains(&Listening { pid: me, ip: IpAddr::V6(Ipv6Addr::LOCALHOST), port: six_port }), "{found:?}");
        assert!(found.iter().all(|l| l.port != 0), "{found:?}");
        assert!(listening(&[u32::MAX - 7]).is_empty(), "no such process");
    }
}
