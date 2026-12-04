//! Tabs torn out of a window and dropped into another
//! (`docs/design/tab-tear-out.md`). A tab's pill, a tab's row or a group's
//! header dragged well past its window's edge (`tab_sidebar::torn_out`,
//! `TEAR_AFTER`) goes, let go there, into a window of its own, opened the
//! size of the one it left with its title bar under the pointer; let go
//! over another of Flow's windows' title bar or pinned sidebar, in among
//! that window's tabs, where the gap drawn there shows. Flow can't draw
//! outside its windows, so past the edge only the pointer says so. Wayland
//! tells no window where it or the others are: there a tab let go outside
//! its window waits a moment for another to say the pointer came in over
//! its title bar or pinned sidebar (`WAYLAND_DROP_WAIT`), else opens a
//! window where the compositor puts it.

use super::*;
use crate::tab_groups::Moving;
use crate::tab_sidebar::{self, Drop, RowId};

/// How long, on Wayland, a tab or group let go outside its window waits
/// for another of Flow's windows to say the pointer came in over its title
/// bar or pinned sidebar, before it opens a window of its own.
const WAYLAND_DROP_WAIT: Duration = Duration::from_millis(250);

/// What's dragged over another of Flow's windows: where there it would
/// land, as that window shows it.
pub(super) struct DragOver {
    pub(super) window: WindowId,
    pub(super) to: Drop,
    /// The pointer, in that window's pixels.
    at: (f32, f32),
    /// The tab's or the group's name, which that window shows beside the
    /// pointer.
    pub(super) name: String,
}

/// A tab or group let go outside its window on Wayland, waiting
/// `WAYLAND_DROP_WAIT` for another window to take it.
pub(super) struct TearWait {
    from: WindowId,
    row: RowId,
    size: (f64, f64),
    since: Instant,
}

impl App {
    /// What's dragged from another window over this one, where it is.
    pub(super) fn drag_over_here(&self) -> Option<&DragOver> {
        self.drag_over.as_ref().filter(|o| Some(o.window) == self.here())
    }

    /// Point `raw` of this window on the screen, in pixels; none where the
    /// system doesn't say (Wayland).
    fn on_screen(&self, raw: (f32, f32)) -> Option<(i32, i32)> {
        let at = self.window.as_ref()?.inner_position().ok()?;
        Some((at.x + raw.0.round() as i32, at.y + raw.1.round() as i32))
    }

    /// Whether window point `raw` is far enough past the window's edge for
    /// what's dragged there to be torn out of it.
    pub(super) fn tears_out(&self, raw: (f32, f32)) -> bool {
        let Some(w) = &self.window else { return false };
        let size = w.inner_size();
        tab_sidebar::torn_out((size.width as f32, size.height as f32), raw, tab_sidebar::TEAR_AFTER * self.scale)
    }

    /// What's `moving` for row `row` dragged.
    fn moving_of(&self, row: RowId) -> Option<Moving> {
        match row {
            RowId::Tab(_) => self.tab_of(row).map(Moving::Tab),
            RowId::Group(g) => Some(Moving::Group(g)),
            RowId::Pane(..) => None,
        }
    }

    /// Whether row `row` holds every tab of this window, which torn out
    /// would only move the window.
    fn holds_every_tab(&self, row: RowId) -> bool {
        match row {
            RowId::Tab(_) => self.tabs.len() <= 1,
            RowId::Group(g) => self.tabs.iter().all(|t| t.group == Some(g)),
            RowId::Pane(..) => false,
        }
    }

    /// Where row `dragged`, torn out at window point `raw`, would go: into
    /// another of Flow's windows, the one last in front among those under
    /// the pointer, where its title bar or pinned sidebar would take it
    /// (`incoming_drop`); else into a window of its own, unless it's every
    /// tab here. Where the system won't say where windows are (Wayland),
    /// a window of its own, which another may take as it's let go.
    pub(super) fn drop_elsewhere(&mut self, raw: (f32, f32), dragged: RowId) -> (Option<Drop>, Option<DragOver>) {
        let Some(screen) = self.on_screen(raw) else { return (Some(Drop::NewWindow), None) };
        let group = matches!(dragged, RowId::Group(_));
        let under = self.other_windows().into_iter().find_map(|(id, w)| {
            let (at, size) = (w.inner_position().ok()?, w.inner_size());
            let local = ((screen.0 - at.x) as f32, (screen.1 - at.y) as f32);
            (local.0 >= 0.0 && local.1 >= 0.0 && local.0 < size.width as f32 && local.1 < size.height as f32).then_some((id, local))
        });
        if let Some((id, local)) = under {
            if let Some(to) = self.in_window(id, |app| app.incoming_drop(local, group)).flatten() {
                return (None, Some(DragOver { window: id, to, at: local, name: self.drag_name(dragged) }));
            }
        }
        match self.holds_every_tab(dragged) {
            true => (None, None),
            false => (Some(Drop::NewWindow), None),
        }
    }

    /// Where a tab or a group (`group`) from another window would land in
    /// this one with the pointer at `p`: along its title bar while the
    /// pointer's in it (or a little under it), by its pills as the frame
    /// drew them; else in its sidebar where it's pinned and the pointer's
    /// over it. None elsewhere, as over a window closing.
    pub(super) fn incoming_drop(&self, p: (f32, f32), group: bool) -> Option<Drop> {
        if self.closing_here() || p.1 < 0.0 {
            return None;
        }
        if p.1 <= self.layout.title.h + 10.0 * self.scale {
            let (over, part) = self.pill_under(p.0)?;
            return Some(tab_sidebar::incoming_bar_drop(&self.listed(), group, over, part));
        }
        if !self.sidebar_pinned() {
            return None;
        }
        let (over, part) = self.sidebar_row_under(p)?;
        let group_of = |id: u64| self.tabs.iter().find(|t| t.id == id).and_then(|t| t.group);
        Some(tab_sidebar::incoming_drop_at(&self.sidebar.rows, group_of, group, over, part))
    }

    /// What's dragged is over another window now, or none: the one it
    /// left draws without its gap, and the one it's over draws its gap and
    /// the name beside the pointer, which it takes as its own.
    pub(super) fn set_drag_over(&mut self, over: Option<DragOver>) {
        let was = self.drag_over.as_ref().map(|o| o.window);
        let now = over.as_ref().map(|o| (o.window, o.at));
        self.drag_over = over;
        if let Some(was) = was.filter(|w| Some(*w) != now.map(|n| n.0)) {
            self.in_window(was, |app| app.request_redraw());
        }
        // Its name follows the pointer there.
        if let Some((id, at)) = now {
            self.in_window(id, |app| {
                app.mouse = at;
                app.request_redraw();
            });
        }
    }

    /// Row `row` let go over window `to`'s title bar or pinned sidebar at
    /// `drop`: the tab or group moves there, still running, at the gap
    /// shown, and that window comes in front with it; this one, left with
    /// no tab, closes.
    pub(super) fn drop_into_window(&mut self, el: &ActiveEventLoop, row: RowId, to: WindowId, drop: Drop) {
        let Some(moving) = self.moving_of(row) else { return };
        let Some(taken) = self.take_out_tabs(moving) else { return };
        if !self.window_ids().contains(&to) {
            // Gone meanwhile: back where it was, at the end.
            self.put_in_tabs(taken, None, None);
            return;
        }
        self.in_window(to, |app| {
            let (before, join) = app.landing_of(drop);
            app.put_in_tabs(taken, before, join);
        });
        if self.tabs.is_empty() {
            self.close_window(el);
        }
        if self.enter(to) {
            self.front = Some(to);
            self.raise(to);
            if let Some(w) = self.window.clone() {
                self.bring_forward(&w);
                w.focus_window();
            }
        }
    }

    /// The tab before which, and the group beside which, tabs from another
    /// window land at `drop` here (`put_in_tabs`).
    fn landing_of(&self, drop: Drop) -> (Option<usize>, Option<u64>) {
        let listed = self.listed();
        match drop {
            Drop::Bar { at, group } => ((at < self.tabs.len()).then_some(at), group),
            Drop::Gap { at, group } => (tab_sidebar::landing(&self.sidebar.rows, &listed, at), group),
            // After the group's last tab.
            Drop::Into(g) => (self.tabs.iter().rposition(|t| t.group == Some(g)).map(|i| i + 1).filter(|&i| i < self.tabs.len()), Some(g)),
            Drop::NewWindow => (None, None),
        }
    }

    /// Row `row` let go outside every window: into a window of its own,
    /// the size of this one, its title bar under the pointer, where the
    /// pill it's dragged by would be, and kept on its screen; on Wayland,
    /// once no other window has taken it in `WAYLAND_DROP_WAIT`.
    pub(super) fn tear_out(&mut self, el: &ActiveEventLoop, row: RowId) {
        let Some(from) = self.here() else { return };
        let (size, _) = self.beside_here();
        let Some(screen) = self.on_screen(self.mouse_raw) else {
            self.tear_wait = Some(TearWait { from, row, size, since: Instant::now() });
            return;
        };
        if self.holds_every_tab(row) {
            return;
        }
        let Some(moving) = self.moving_of(row) else { return };
        // The pointer over the new window's first pill, its title bar's
        // middle.
        let pill = self.pills.first().map_or(80.0 * self.scale, |r| r.x + r.w.min(60.0 * self.scale) * 0.5);
        let place = PhysicalPosition::new(screen.0 - pill.round() as i32, screen.1 - (self.layout.title.h * 0.5).round() as i32);
        let Some(taken) = self.take_out_tabs(moving) else { return };
        self.new_window(el, size, Some(place), windows::NewWith::Tabs(taken));
        if let Some(w) = &self.window {
            self.platform.keep_on_screen(w);
        }
    }

    /// On Wayland, another window says the pointer is at `p` in it, just
    /// after a tab or group was let go outside the window it came from:
    /// over its title bar or pinned sidebar, it takes it.
    pub(super) fn take_torn_out(&mut self, el: &ActiveEventLoop, p: (f32, f32)) {
        let Some(wait) = self.tear_wait.as_ref() else { return };
        let here = self.here();
        if here == Some(wait.from) || wait.since.elapsed() > WAYLAND_DROP_WAIT {
            return;
        }
        let Some(drop) = self.incoming_drop(p, matches!(wait.row, RowId::Group(_))) else { return };
        let Some(wait) = self.tear_wait.take() else { return };
        let Some(to) = here else { return };
        self.in_window(wait.from, |app| app.drop_into_window(el, wait.row, to, drop));
        // `drop_into_window` came forward in `to`; handled from there.
        self.enter(to);
    }

    /// On Wayland, a tab or group let go outside its window that no other
    /// window took in `WAYLAND_DROP_WAIT` opens a window of its own, where
    /// the compositor puts it; when that's due, while it waits.
    pub(super) fn tend_tear_wait(&mut self, el: &ActiveEventLoop) -> Option<Instant> {
        let wait = self.tear_wait.as_ref()?;
        let due = wait.since + WAYLAND_DROP_WAIT;
        if Instant::now() < due {
            return Some(due);
        }
        let wait = self.tear_wait.take()?;
        self.in_window(wait.from, |app| {
            if app.holds_every_tab(wait.row) {
                return;
            }
            let Some(moving) = app.moving_of(wait.row) else { return };
            let Some(taken) = app.take_out_tabs(moving) else { return };
            app.new_window(el, wait.size, None, windows::NewWith::Tabs(taken));
        });
        None
    }
}

impl App {
    /// For snapshots: three more tabs in the snapshot's shell, for the
    /// tear-out's picture; where the first of them is.
    pub(super) fn show_tear_open(&mut self) -> usize {
        let (first, front) = (self.tabs.len(), self.active);
        for _ in 0..3 {
            self.open_tab_at(self.start_profile, None, None, None);
        }
        self.select_tab(front);
        first
    }

    /// For snapshots: the tabs `show_tear_open` opened, named as a server,
    /// its tests and notes, drawn as two windows side by side
    /// (`side_by_side`): this one, the tests' pill dimmed as they're
    /// dragged out of it, and another holding the server, the gap after
    /// its pill where the tests would land and their name beside the
    /// pointer; written as `tear-out.png`, then everything as it was.
    pub(super) fn show_tear(&mut self, path: &std::path::Path, first: usize, el: &ActiveEventLoop) {
        let Some(here) = self.here() else { return };
        if self.tabs.len() < first + 3 || self.active >= first {
            log::warn!("the tear-out's snapshot has no tabs to show");
            return;
        }
        for (k, name) in ["server", "tests", "notes"].into_iter().enumerate() {
            self.tabs[first + k].name = Some(name.to_string());
        }
        let (front, away) = (self.active, self.mouse);
        let tests = RowId::Tab(self.tabs[first + 1].id);
        let name = self.drag_name(tests);
        // This window: the server gone to the other already, the tests on
        // their way out, the pointer past its edge.
        let server = self.tabs.remove(first);
        self.select_tab(front);
        self.sidebar.drag = Some((tests, Some(Drop::NewWindow)));
        self.mouse = (-1000.0, -1000.0);
        self.pane_looks.clear();
        self.relayout();
        let this = self.capture_pixels(false);
        // The other: the server alone, the tests coming in after it.
        self.sidebar.drag = None;
        let rest = std::mem::replace(&mut self.tabs, vec![server]);
        let groups = std::mem::take(&mut self.groups);
        self.select_tab(0);
        self.pane_looks.clear();
        self.relayout();
        // Drawn once for its pill's place.
        let _ = self.capture_pixels(false);
        let at = self.pills.first().map_or((200.0, 20.0), |r| (r.x + r.w + 12.0 * self.scale, self.layout.title.h * 0.5));
        self.drag_over = Some(DragOver { window: here, to: Drop::Bar { at: 1, group: None }, at, name });
        self.mouse = at;
        let other = self.capture_pixels(false);
        // As it was.
        self.drag_over = None;
        let server = std::mem::replace(&mut self.tabs, rest);
        self.tabs.splice(first..first, server);
        self.groups = groups;
        self.mouse = away;
        self.select_tab(front);
        self.pane_looks.clear();
        self.relayout();
        if let (Some(this), Some(other)) = (this, other) {
            let (w, h, pixels) = super::side_by_side(&this, &other, 48, 64, super::snapshot_wallpaper);
            if let Err(err) = super::write_png(path, w, h, &pixels) {
                log::error!("could not write {}: {err}", path.display());
            }
        }
        for i in (first..first + 3).rev() {
            self.close_tab(i, el);
        }
        self.select_tab(front.min(self.tabs.len().saturating_sub(1)));
    }
}
