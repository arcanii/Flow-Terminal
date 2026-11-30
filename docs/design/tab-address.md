# A server's address on a tab's line

Asked for with the tab sidebar on 2026-11-27, from a picture of another
app's sidebar in which a tab running a server showed `localhost:8765` on
its line. Left out of the sidebar's own design (`tab-groups.md`), since
Flow didn't read the ports a tab's programs listen on; backlogged on its
own on 2026-11-28 and started on 2026-11-30, on the user's word, for
0.1.50.

## What it does

- Where a program in a pane (its shell, or anything under it) listens on
  a TCP port, the pane's line in the sidebar says where. While a command
  runs, after it: `• npm run dev · localhost:5173`, the address whole and
  the command cut to make room. Once nothing runs (a server started in
  the background with `&`), the address alone, ahead of how the last
  command ended, its branch and its folder, since it lasts longer than
  any of them. A program's progress still comes first.
- **Its host:** `localhost` for a port bound to the loopback addresses or
  to every interface (`127.0.0.1`, `::1`, `0.0.0.0`, `::`); otherwise the
  address it's bound to (an IPv6 one in brackets).
- **Several ports:** the lowest, and how many more (`localhost:3000 +1`).
  A port bound on both IPv4 and IPv6 counts once.
- **Opening it:** a tab's menu (its row's …, a right click on its row or
  its pill) has **Open localhost:5173** after Rename while its pane in
  front listens, which opens `http://localhost:5173/` in the browser
  through `App::open_url`. The row itself still chooses the tab.
- **Readers** hear it as the rest of the line, its description.
- **Left out:** the tab card under a pill (it says what a tab uses, and
  could say this too, later); UDP; a click on the address itself.

## Reading the ports

- `Platform::listening(pids)`: the TCP sockets in the listening state that
  these processes hold, each a `resources::Listening` (its process, its
  address, its port); none where the system can't say.
  - **The Mac:** each process's descriptors (`proc_pidinfo`'s
    `PROC_PIDLISTFDS`), and for each socket `proc_pidfdinfo`'s
    `PROC_PIDFDSOCKETINFO` into `struct socket_fdinfo`, written out in
    `macos/src/processes.rs` from `<sys/proc_info.h>` (792 bytes, which a
    test holds it to), taking TCP ones (`SOCKINFO_TCP`) in `TSI_S_LISTEN`,
    the port from network order. A test listens on a free port itself and
    finds it.
  - **Linux:** each process's `/proc/<pid>/fd` links (`socket:[inode]`)
    matched to `/proc/net/tcp` and `tcp6`'s rows in state `0A` (LISTEN),
    read in core (`resources::linux_listening`), so the parsing is tested
    anywhere on made-up text, the addresses written as the kernel writes
    them (each 32-bit word in the host's order).
  - **Windows:** `GetExtendedTcpTable` with `TCP_TABLE_OWNER_PID_LISTENER`
    for IPv4 and IPv6, each row's owning process matched to the pane's
    (`windows/src/processes.rs`). Written on the Mac without being built,
    it built and passed on Windows as written for Windows' 0.1.50, whose
    try found servers in PowerShell, cmd and Git Bash tabs (WSL's not
    tried).
- **When:** on the `flow-usage` thread with the tabs' programs
  (`App::ask_usage`), at most every `USAGE_EVERY` (a second), while the
  sidebar is out as well as while a tab's card or About's Resources shows;
  never otherwise. Each pane's reading keeps its `listening` beside its
  programs (`resources::Reading`).
- A process the user can't read (another user's) is passed over, as for
  what a tab uses.

## Where it lives

- `resources::Listening`, `resources::address` (the shown host, port and
  how many more, from a pane's listeners), `resources::linux_listening`.
- `tab_sidebar::Doing::address`, `Line::Running { command, address }`
  and `Line::Listening`, chosen by `tab_sidebar::line`;
  `MenuItem::OpenAddress` in `tab_menu` when the pane in front listens.
- `ui::draw_sidebar_line` draws the address in the accent of the branch's
  line; `App::line_words` says it for readers.
- Snapshots: the made-up "server" tab's line shows `npm run dev ·
  localhost:5173` in `tab-sidebar.png`.

## Tests

- `tab_sidebar::line`'s order with an address, running and alone.
- `resources::address`: loopback and every interface as `localhost`,
  another address as itself, IPv6 in brackets, the lowest port and the
  count of the rest, a port on both families once.
- The Linux parser on made-up `/proc/net/tcp` and `tcp6` text and fd
  links in a scratch folder.
- The Mac's reader against a listener the test opens, IPv4 and IPv6, and
  `socket_fdinfo`'s size.
- `tab_menu` with and without an address.
