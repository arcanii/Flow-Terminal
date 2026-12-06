# Tabs torn out into windows of their own

Asked for on 2026-12-04: drag a tab out of Flow's window and let go
outside it, and the tab opens in a new Flow window of its own, still
running, as Chrome and Firefox do with theirs; a tab dragged onto another
Flow window's title bar goes in among that window's tabs. It builds on the
drag tabs already had in the title bar and the tab sidebar (0.1.49,
`tab-groups.md`, Dragging), which did nothing when let go outside the
window, and on a Flow that had one window. For 0.1.51.

## One Flow, several windows

A torn-out tab keeps its shell and whatever runs in it, so there were two
ways to build it, weighed against the code and put to the user, who chose
the first:

- **One Flow process with several windows**, as kitty, WezTerm and Windows
  Terminal move tabs between theirs. The session never leaves the process.
  `Tab`, `Pane` and `Session` hold nothing tied to a window; each renderer
  keeps pictures by their serial, so a tab that moves just uploads them to
  its new window's; and every platform call already takes the window it
  acts on. What's single is `App`.
- **A second Flow process handed the tab's pty**, set aside:
  - Windows can't: resizing a ConPTY goes through a handle inside the
    pseudoconsole that only the process that made it can use, and
    portable-pty keeps it private.
  - The shell stays the first Flow's child, so the second can't learn how
    it ended.
  - alacritty's `Term` can't be written out (its modes, saved cursor,
    charsets and scroll region are private), so the screen would be drawn
    again from escape codes, losing some of it; pictures and models sent
    again.
  - The shell's environment names the first Flow: its `FLOW_FIRST` folder
    is named by that Flow's pid and swept once it's gone.
  - Two Flows would both write config.toml and tabs.json, which is why a
    second start of Flow brings the first forward (`put-away.md`); and only
    one can listen for outside apps or hold the hotkey.

## What the user sees

- **Tearing out.** A tab's pill (or its row in the sidebar) dragged past
  the window's edge and let go there opens in a new window: as big as the
  window it left, its title bar under the pointer where it was let go,
  kept on that screen. The window it left loses it, and closes if it was
  its last. A pointer a little above the title bar (`TEAR_AFTER`) still
  counts as the bar, so a drag that strays up makes no window.
- **During the drag.** Flow can't draw outside its window, so past the edge
  the pointer alone says a window will be made (`CursorIcon::Copy`), the
  pill still dimmed; it opens on release. Esc, or coming back in, calls it
  off, as before.
- **Groups.** A group's header dragged out of the window takes the whole
  group into the new window, still a group. A tab dragged out alone leaves
  its group, keeping the group's theme as its own, so it looks the same.
- **Dropping into another window.** Over another Flow window, the drag
  lands as it would there: in its title bar, or its sidebar where it's
  pinned, the gap line drawn in that window as the pointer passes. A group
  lands in a loose gap, its title bar's too. Let go, the tab (or group) goes
  in there and that window comes forward with it in front.
- **Move to New Window** in a tab's menu (its pill's and its sidebar
  row's) and a group's (the whole group), and **Move Tab to New Window** in
  the palette and the Mac's Window menu, which screen readers reach too,
  since they can't drag; and **New Window** (⌘N on the Mac,
  Ctrl+Shift+N elsewhere, `keys::TABLE`, so it can be changed), a window
  the size of the one in front, set down and right of it by a title bar's
  height, with a tab of Settings' shell in it.
- **Each window is titled** by its tab in front ("zsh 2 — Flow",
  `access.window`, set by `title_window` as it changes, `App::titled`), so
  the Mac's Window menu (`setWindowsMenu`, which lists them by itself),
  Mission Control, the taskbar and screen readers tell them apart.
- **Closing a window** that isn't the last (its close box, ⌘W on its last
  tab, its last shell exiting) ends its tabs, asking first while something
  runs, as closing a tab does (a toast and the same close again within
  `CONFIRM_WINDOW`). The window in front before it comes in front
  (`next_in_front`, by `stacking`, one closing too only where every other
  is). The last window closing quits Flow and keeps its tabs for next
  time, as before; ⌘Q quits and keeps every window's.

## Shared, and each window's own

- **The assistant** is one conversation, one agent, one journal task. Its
  panel may be open in any window: whether it's open, its scroll, what's
  selected and how it's laid out are each window's; the conversation and
  the input are shared. Its commands go to the pane in front of the window
  last in front, and its own panes open there.
- **Settings** opens in one window at a time: asked for in another, it
  closes where it was (saving) and opens there (`App::settings_in`, which
  `settings_here` keeps as each window draws). It's on that window's tab
  in front.
- **The tab sidebar** is each window's, listing its own tabs; pinned, its
  width and the rest are settings every window follows.
- **The hotkey** drops down and puts away the window last in front
  (`HotkeyHeld::window`, the one dropped; `dropped_here`, `enter_dropped`,
  through which the slide and the hiding on losing the keys go); the
  others are ordinary windows. On the Mac, putting Flow away hides the app,
  every window with it, as before. **On top** stays one setting that every
  window follows.
- **The Mac's menus** act on the window in front; Flow keeps one Dock icon.
- **A notification's click** brings forward the window holding its tab.
- **Outside apps' panes** open in the window in front when they're opened,
  and are found by session wherever they are after.
- **A flow command's tab** opens in the asking pane's window.
- **Screen readers** get an AccessKit adapter for each window.
- **A moved tab** keeps its number, unless the window it joins has a tab of
  that number, then it takes the lowest free one there.

## Quitting and starting again

`tabs.json` keeps each window: its tabs, groups and tab in front, its size
and its place. The window in front is at the file's top level (`tabs`,
`groups`, `active`, as before, and `window` for its size and place), so an
older Flow still opens it; the others follow in `windows`, each the same
shape. An older file has neither and opens as one window, at Settings'
width and height, as before.

- Every window comes back to its size and place, the first too
  (`OpenWindow`: its size in logical points, its outer place in pixels,
  maximized; `App::window_kept`, `window_as_kept`). A place stands only
  where a screen holds its title bar, a row `HOLD_AT` into it and at least
  `HOLD_WIDTH` of it across (`on_a_screen`, pure and tested), else the
  system places the window, at its size. A size smaller than Flow's least
  window is Settings'. Wayland keeps the size alone, giving no place.
- The window in front opens first, as Flow starts (`create_window`), the
  others after it (`open_kept_windows`, `NewWith::Kept`), and then it's
  given the keys again.
- The window written first is the one the user had in front. As the Mac
  quits Flow, winit closes every window (`notify_windows_of_exit`, in the
  order they were made) before `exiting`, and AppKit gives the keys to the
  next as each goes: so the window in front, where it was made first,
  lost its place to another just before the tabs were saved (found in the
  test copy, 2026-12-04). winit queues `Destroyed` as a window closes,
  before the next gets the keys, and Flow takes a window it closes out of
  its list before letting it go, so a `Destroyed` for one it still holds
  is the system's: it sets `App::going`, after which a window given the
  keys isn't `front`.
- A window dropped down by the hotkey, or full screen, keeps nothing of
  its size or place: it comes back at Settings' size where the system puts
  it.
- `OpenTabs::every_window` reads the windows back, leaving out any with no
  tabs; `of_windows` writes them; `every_tab` is what the older fixes
  (`bring_glass_up`, `fill_in`) go over.
- With Reopen tabs at start off, the first window still comes back to its
  size and place, with a fresh tab.
- Restart leaves the windows where they are and opens each one's tabs
  again; an update's hand-over (`hand_over`) saves them all.

## How App becomes several windows

**Swap-in.** `App`'s own fields keep their names and mean "the window being
handled". The ones that are each window's are listed once, in one macro
(`per_window!`), which makes `struct Win` (a window waiting), `Win::fresh`
and the swap. The other windows wait in `App::parked`, and `enter(id)` swaps
the one named in (`enter_front`, `each_window`, `each_other_window`,
`in_window(id, f)`, which enters, runs `f` and enters back, and
`in_window_of(session, f)`). `App::stacking` lists the windows front first,
which `raise` keeps as each gets the keys, and `other_windows` reads it for
the drag. So the hundreds of uses of `self.tabs`, `self.layout`,
`self.sidebar` and the rest mean what they meant, and with one window
nothing changes. A field left out of the list is silently shared: the list
sits beside `App`'s struct, and CLAUDE.md says so.

Set aside:
- Writing every use as `self.windows[self.here].…`: hundreds of edits, and
  borrows of one field beside another (`self.tabs` with `self.branches`)
  would no longer split.
- One tab list for every window with a window id on each tab: a tab's place
  in `self.tabs` is its place in the bar (`Hit::Tab(i)`, the pills,
  `cycle_tab`, `number_for`, the sidebar's rows, `TabGroups::settle`), so
  every one of those would need a range.

**Each window's own:** the window, its renderer, the AccessKit reader, the
scale, layout, hits and pills; what it wears (`config`, `worn_for`,
`pane_looks`, `worn_as`, `worn_gen`); its tabs, the one in front, its groups,
sidebar, renaming and tab picker; the pointer, keys and drags (`modifiers`,
`mouse`, `link`, `selecting`, the dividers', panel's and scrollbars'
drags, `focused`, Caps Lock, the input method); frames and the cursor
(`last_redraw`, `seen`, `changed_at`, `output_waiting`, the glide and the
blink); the liquid and glass (`fx`, `signals`, `wash`, the bell's flash,
models and pictures due); and what's over it (the toast, Settings, the key
dialog, find, the palette, the history's search, help, About, the update
and restart cards, recording). Of the assistant's panel, `open`, `focus`,
`scroll`, `selection`, `laid`, `input_laid` and `model_pick`; of what tabs
use, the card's hover and what About's Resources shows.

**Shared:** the platform, the event loop's proxy, the waker, the user's own
config, the shell profiles, session ids (unique across windows), the
assistant's conversation and agent and tools, memory, outside apps,
servers, history, the palette's recent picks, apps, updates, power, sound,
the hotkey (with the window it dropped), the confirmations' clocks, and
`flow_tabs`.

**Events reach their window.** Only `window_event`, `user_event` and
`about_to_wait` choose:
- `window_event` enters the window it names; `Access` events the window
  their `window_id` names.
- `ChildExited` and a notification's click enter the window holding the
  session.
- Menus' `Command`, `Insert`, the hotkey, a second start, and the
  assistant's and outside apps' events enter the window last in front
  (`front`); the assistant's reply redraws every window whose panel is
  open.
- `Usage` and `GitHead` change shared data, then redraw the windows that
  show it.
- `about_to_wait` does Flow's own tending once, in the front window (the
  assistant's tools and helpers, outside apps, the flow command's tabs,
  power, the drop-down's slide, entering the dropped window), and each
  window's in turn (`tend_window`: commands done, settings asked from a
  pane, history, bells, the update tab, frames due, the blink, recording,
  Caps Lock), so a window that isn't drawn (covered on the Mac) still
  answers `flow-settings` and the flow command. One `ControlFlow` is set
  from the soonest any window needs.
- `Wake` has no window: each session's waker also sets a flag of its own,
  and only the windows holding a session that woke are drawn.

**Looking across windows.** `session_by_id` searches every window, since
its callers take none for "closed" (`work_session`, outside apps' `runs`,
the flow command's wait). `in_window_of(session, f)` enters the window
holding a session, runs `f` and enters back: `ask_user_to_answer`,
`close_pane_of`, `notify_assistant`, a notification's click, the flow
command and `settings_answer`. Helpers that cross windows take a session or
tab id, never an index, which another window's means nothing in. Restart,
`open_tabs`, `reopen`, `hand_over`, `exiting`, `a_tab_is_busy` and asking
what tabs use cover every window. Notifications ask whether any Flow window
has the keys, not the one entered; the machines' sounds and the liquid's
play for the window in front alone, or they'd be heard twice.

**The config each window wears.** Today `config` is what the tab in front
wears and `base` the user's own while a tab's look is worn
(`base.unwrap_or(config)` is the user's). With windows:
- `user: Config` is shared, and always the user's own; it takes `base`'s
  place. `user_gen` goes up only when `user` changes (`Config` and what's in
  it derive `PartialEq`).
- Each window's `config` is its tab in front's look on `user`
  (`tab_wearing`), or `user` while Settings is on New tabs; `worn_as` is
  that config as it was put on, and `worn_gen` the `user_gen` it was made
  from.
- **Leaving a window**, where its `config` isn't `worn_as` (Settings, the
  font size's keys), `keep_worn` first: its look goes to its tab, the rest
  to `user`. So no window waiting holds an edit not kept.
- **Entering one** sets the process-wide ink (`palette::set_ink`) to its own
  and nothing else; `fit_look` wears again only where its tab in front
  changed or `worn_gen` is behind `user_gen`.
- `wear_look` compares with that window's own config before, so the liquid
  cleared, the atlas's font and the backdrop change only where that window's
  look did, never at a switch.
- `follow_config` splits into Flow's part (keys, language, menus, sound,
  the provider, power, the hotkey, outside apps, servers) and each window's
  (vsync, Option as Meta, on top, the sidebar's pin, the layout).

**Process-wide values.** `graphics::take_gone` (pictures gone, whose
textures go at the next frame) is taken once and handed to every window's
renderer. The Mac's `MenuState` is set by the window in front alone. The
Mac's drop-down keeps the dropped window's collection behavior and lets
only that window past `constrainFrameRect:` (`hotkey.rs`), and another
window dropping first undrops the one before.
`setAllowsAutomaticWindowTabbing(false)` stays, or macOS's "prefer tabs"
would gather Flow's windows into its own tabs.

**Making a window.** `create_window` splits into Flow's own start (power,
the first tabs of every window, the carry-on offer, the updater, carried
apps, menus, the hotkey, outside apps, servers) and `open_window(size,
place)` for each window (its attributes, backdrop, Option as Meta,
`window_created`, its controls, its AccessKit adapter, its renderer, fonts,
layout, first frame, shown, on top, the sidebar's pin). `resumed` starts
Flow once. `new_window` opens one with what `NewWith` says: a tab of
Settings' shell (`Shell`, ⌘N's, by `new_window_by_key`), tabs taken out of
another window (`Tabs`, by `take_out_tabs` there and `put_in_tabs` here,
over `TabGroups::take_out` and `put_in`), or a window `tabs.json` kept
(`Kept`). Each window has its own renderer, and so its own wgpu device
(one shared device is left for later); a picture gone is handed to every
one (`Renderer::forget_images`), and each session's waker its own flag
(`Waker::of_session`). Closing one is deferred to `about_to_wait`
(`App::closing`, `close_windows`), since it's the window entered as its
last tab goes; `close_window_asking` is its close box's, asking first while
something runs.

## The drag

Built on the drag there is (`Sidebar::pressed`, `drag`, `App::drop_under`,
`tab_drag_view`, `ui::TabDrag`), which already goes on outside the window:
nothing calls it off at `CursorLeft`, and winit 0.30.13 sends `CursorMoved`
there while the button is held (the Mac's view passes points outside it
while `pressedMouseButtons` isn't 0; Windows `SetCapture`s at a press; X11
grabs the pointer). On the Mac, winit's view class answers
`mouseDownCanMoveWindow` no (`keep_still_under_presses`), for every window.

- **Where it lands** (`app/tear_out.rs`): once the pointer is past the
  window's edge by `TEAR_AFTER` (`tab_sidebar::torn_out`, `App::tears_out`),
  `drop_elsewhere` works out the pointer on the screen (the window's
  `inner_position` and the pointer in it, `on_screen`) and asks the first
  window in `stacking` whose rectangle holds it where it lands
  (`incoming_drop`, in that window, from its pills and rows as its last
  frame drew them: its bar while the pointer is within the title bar or
  just below it, else its pinned sidebar). That's a `DragOver` (the
  window, the `Drop` there, the pointer there and the name dragged), which
  `set_drag_over` has that window draw, its gap line and the name. Outside
  every window, or over one with nowhere to land, it's `Drop::NewWindow`,
  unless the drag would take every tab of its window (`holds_every_tab`),
  when nothing happens.
- **Pure, and tested:** whether a point is outside a window, the
  `TEAR_AFTER` margin, where a tab or group from elsewhere lands in a bar or
  a sidebar (`incoming_bar_drop`, `incoming_drop_at`: nothing is "nowhere
  new" there; a group only in a loose gap), which window is under a point.
- **Letting go** (`sidebar_row_let_go`): `NewWindow` opens a window
  (`tear_out`) and moves the tab or group into it, placed so the first
  pill's middle is under the pointer and kept on the screen; a `DragOver`
  moves it into that window at the gap (`drop_into_window`, `landing_of`)
  and brings that window forward with it in front. `keep_worn` runs in the
  window it leaves before it goes, since it finds the tab by id there.
- **Wayland** gives no place on the screen (`inner_position` fails), so
  `NewWindow` is "outside this window"; let go there, the tab waits
  `WAYLAND_DROP_WAIT` (about a quarter second): a Flow window that reports
  the pointer coming in over its title bar or pinned sidebar meanwhile takes
  it there, else it opens in a new window where the compositor puts it
  (`TearWait`, `take_torn_out` from `CursorMoved`, `tend_tear_wait` from
  `about_to_wait`). (`xdg_toplevel_drag`, which lets a window follow the
  pointer, isn't in winit.)
- **Tried on Linux's Wayland** for 0.1.51 (2026-12-04, GNOME 50.1's
  mutter on one 5K screen, in a test copy): a tab or a group let go over
  the desktop opens in a window of its own where mutter puts it, centred
  there since GNOME's `center-new-windows` is on, never where it was let
  go. Every drop aimed at another window's title bar or pinned sidebar
  landed, six of six, that window hearing the pointer 0, 0, 0, 135, 191
  and 239 ms after the let-go, so the quarter second has little to spare
  for a hand still moving. Let go over another window's terminal, or its
  sidebar popped out but not pinned, the tab opens a window of its own,
  as everywhere. `tabs.json` kept every window and its size, and Quit
  and Settings' Restart brought them back, GNOME placing each afresh.
  GNOME 50's mutter offers `xdg_toplevel_drag_v1`, which would have the
  window ride under the pointer and stay where it's let go (BACKLOG.md).
  X11 (through XWayland) wasn't tried before the release: the user chose
  to release without it.

## The picture

After the tab sidebar's, snapshots open three tabs named server, tests and
notes (`TEAR_STAGE`, `show_tear`), draw the window with tests being dragged
out past its edge and the server tab already in a second window, that
window with the drag's gap line in its bar, and lay the two at half size
side by side over the made-up wallpaper (`side_by_side`, which averages
each 2 × 2 block, `snapshot_wallpaper`): `tear-out.png`, from made-up
inputs as every snapshot is. The second window is the first's own drawing
with its tabs swapped, since a snapshot's window is hidden and one is
enough.

## Steps

Each leaves Flow working, and is tried by the user in a test copy (a
scratch HOME and its own `FLOW_MCP_SOCKET`) and committed on their word.

1. **The split, with one window.** `user` and the worn config; Flow's own
   start apart from each window's; `per_window!`, `enter`, `each_window`,
   `in_window_of`; events routed; the scans across windows; `take_gone`
   handed out; each session's wake flag. Nothing changes that can be seen.
2. **More windows.** New Window, Move Tab to New Window and Move Group to
   New Window; closing a window; Settings in one window at a time; the
   drop-down's window; window titles; the Mac's statics.
3. **tabs.json** for every window, with size and place.
4. **The drag** out of a window and into another.
5. **The picture and the words:** `tear-out.png`, the manual's terminal,
   keys and accessibility pages, help's tabs page, CLAUDE.md, the README's
   Why Flow, BACKLOG.md.

## Left out

- A window that follows the pointer while the tab is still held, as
  Chrome's does: Wayland can only through `xdg_toplevel_drag_v1`, which
  winit hasn't, and the first version opens it at release.
- Sharing one wgpu device between windows: each has its own for now.
- Dragging several picked tabs out at once (a plain press lets them go, as
  within a window).
