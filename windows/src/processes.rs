//! A tab's programs on Windows, for what each tab uses: every process from a
//! Toolhelp snapshot, the shell and those under it picked out by parent, each
//! one's working set (`K32GetProcessMemoryInfo`) and time on the CPU
//! (`GetProcessTimes`). A program in WSL runs in WSL's own Linux, out of
//! sight here. And the TCP ports they listen on, for the address on a
//! pane's line in the tab sidebar: the system's tables of listening
//! sockets with the process that owns each (`GetExtendedTcpTable`).

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use flow_core::resources::{self, Listening, Process};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, INVALID_HANDLE_VALUE, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_TCP_STATE_LISTEN, TCP_TABLE_OWNER_PID_LISTENER};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};

/// The TCP sockets `pids` listen on: the rows of IPv4's and IPv6's tables
/// of listening sockets whose owner is one of them. The ports are in
/// network order in each row's low 16 bits, and an IPv4 address in network
/// order as it lies in memory.
pub fn listening(pids: &[u32]) -> Vec<Listening> {
    let wanted: HashSet<u32> = pids.iter().copied().collect();
    let mut found = Vec::new();
    if let Some(table) = tcp_table(AF_INET) {
        for row in rows::<MIB_TCPROW_OWNER_PID>(&table) {
            if row.dwState == MIB_TCP_STATE_LISTEN as u32 && wanted.contains(&row.dwOwningPid) {
                let ip = IpAddr::V4(Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()));
                found.push(Listening { pid: row.dwOwningPid, ip, port: u16::from_be(row.dwLocalPort as u16) });
            }
        }
    }
    if let Some(table) = tcp_table(AF_INET6) {
        for row in rows::<MIB_TCP6ROW_OWNER_PID>(&table) {
            if row.dwState == MIB_TCP_STATE_LISTEN as u32 && wanted.contains(&row.dwOwningPid) {
                let ip = IpAddr::V6(Ipv6Addr::from(row.ucLocalAddr));
                found.push(Listening { pid: row.dwOwningPid, ip, port: u16::from_be(row.dwLocalPort as u16) });
            }
        }
    }
    found
}

/// The system's table of listening TCP sockets of `family` with their
/// owners, as `GetExtendedTcpTable` writes it: its count, then its rows.
/// Kept in words, which its rows' fields are aligned to.
fn tcp_table(family: u16) -> Option<Vec<u32>> {
    let mut table: Vec<u32> = Vec::new();
    let mut size = 0u32;
    // Asked again where sockets opened meanwhile make it larger.
    for _ in 0..4 {
        let at = if table.is_empty() { std::ptr::null_mut() } else { table.as_mut_ptr().cast() };
        // SAFETY: writes at most `size` bytes, the table's room, or with
        // none says how many it needs.
        let r = unsafe { GetExtendedTcpTable(at, &mut size, 0, family as u32, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        match r {
            NO_ERROR if !table.is_empty() => return Some(table),
            NO_ERROR => return None,
            ERROR_INSUFFICIENT_BUFFER => {
                table = vec![0u32; (size as usize).div_ceil(4) + 16];
                size = (table.len() * 4) as u32;
            }
            _ => return None,
        }
    }
    None
}

/// The rows of a table `tcp_table` read: as many as its count says, as far
/// as it holds them.
fn rows<Row: Copy>(table: &[u32]) -> Vec<Row> {
    let Some(&n) = table.first() else { return Vec::new() };
    let bytes = table.len() * 4;
    let each = std::mem::size_of::<Row>();
    (0..n as usize)
        .take_while(|k| 4 + (k + 1) * each <= bytes)
        // SAFETY: the row lies within the table, after its count; read
        // unaligned, so no alignment is assumed.
        .map(|k| unsafe { std::ptr::read_unaligned(table.as_ptr().cast::<u8>().add(4 + k * each).cast::<Row>()) })
        .collect()
}

/// Process `root` and every one under it, `root` first; empty if it's gone.
pub fn processes(root: u32) -> Vec<Process> {
    // SAFETY: a snapshot of every process, closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return Vec::new();
    }
    let mut all = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: the entry's size is set, as the snapshot's walk asks.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while more {
        let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
        let name = name.strip_suffix(".exe").unwrap_or(&name).to_string();
        all.push(Process { pid: entry.th32ProcessID, parent: entry.th32ParentProcessID, name, memory: 0, cpu: Duration::ZERO });
        // SAFETY: as above, the same entry.
        more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: the snapshot taken above.
    unsafe { CloseHandle(snapshot) };
    let mut found = resources::under(all, root);
    for process in &mut found {
        read_use(process);
    }
    found
}

/// Its memory and time on the CPU, where Windows lets them be read.
fn read_use(process: &mut Process) {
    let open = |access| -> HANDLE {
        // SAFETY: opened to read its counters, closed below; null if refused.
        unsafe { OpenProcess(access, 0, process.pid) }
    };
    let mut handle = open(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ);
    if handle.is_null() {
        handle = open(PROCESS_QUERY_LIMITED_INFORMATION);
    }
    if handle.is_null() {
        return;
    }
    let mut counters = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    // SAFETY: fills one PROCESS_MEMORY_COUNTERS of the size given.
    if unsafe { K32GetProcessMemoryInfo(handle, &mut counters, counters.cb) } != 0 {
        process.memory = counters.WorkingSetSize as u64;
    }
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: fills four FILETIMEs.
    if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) } != 0 {
        // In hundreds of nanoseconds.
        let hundreds = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        process.cpu = Duration::from_nanos(hundreds(kernel).saturating_add(hundreds(user)).saturating_mul(100));
    }
    // SAFETY: the handle opened above.
    unsafe { CloseHandle(handle) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_and_a_child_it_started_are_found_with_their_use() {
        let mut child = std::process::Command::new("cmd").args(["/c", "ping -n 3 127.0.0.1 >nul"]).spawn().unwrap();
        let me = std::process::id();
        let found = processes(me);
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(found.first().map(|p| p.pid), Some(me));
        assert!(found[0].memory > 1 << 20, "{:?}", found[0]);
        let cmd = found.iter().find(|p| p.pid == child.id()).expect("the child");
        assert_eq!((cmd.name.as_str(), cmd.parent), ("cmd", me));
        assert!(processes(u32::MAX - 7).is_empty(), "no such process");
    }

    #[test]
    fn the_ports_this_process_listens_on_are_found_with_their_addresses() {
        let four = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let six = std::net::TcpListener::bind("[::1]:0").unwrap();
        // A connection made isn't one listening.
        let _out = std::net::TcpStream::connect(four.local_addr().unwrap()).unwrap();
        let me = std::process::id();
        let found = listening(&[me]);
        let (four_port, six_port) = (four.local_addr().unwrap().port(), six.local_addr().unwrap().port());
        assert!(found.contains(&Listening { pid: me, ip: IpAddr::V4(Ipv4Addr::LOCALHOST), port: four_port }), "{found:?}");
        assert!(found.contains(&Listening { pid: me, ip: IpAddr::V6(Ipv6Addr::LOCALHOST), port: six_port }), "{found:?}");
        assert!(listening(&[u32::MAX - 7]).is_empty(), "no such process");
    }
}
