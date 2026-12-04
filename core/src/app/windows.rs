//! Flow's windows (`docs/design/tab-tear-out.md`). One Flow keeps them all,
//! so a tab moved from one to another keeps its shell and whatever runs in
//! it. `App`'s fields mean the window being handled: those that are each
//! window's own are listed once below, in `per_window!`, which makes
//! [`Win`], a window waiting, and the swap that puts one in `App`'s place
//! ([`App::enter`]). The others wait in `App::parked`. Every field not
//! listed here is every window's: a new field that's each window's own
//! goes in this list, or it's silently shared.

use super::*;

/// Makes [`Win`] from its fields (each a field of `App`, by its path,
/// a name here, its type and what a new window starts with, given its
/// worn config as `$config`), `Win::fresh` and the swap.
macro_rules! per_window {
    ($config:ident; $($first:ident $(. $rest:ident)* => $name:ident: $ty:ty = $init:expr,)*) => {
        /// A window Flow isn't handling just now: its share of `App`'s
        /// state, as it was when Flow left it.
        pub(super) struct Win {
            $($name: $ty,)*
        }

        impl Win {
            /// A new window's state, wearing `config`, before its window is
            /// made.
            pub(super) fn fresh($config: Config) -> Win {
                Win { $($name: $init,)* }
            }

            /// Puts this window's state in `app`'s place, and `app`'s here.
            fn swap(&mut self, app: &mut App) {
                $(std::mem::swap(&mut app.$first $(.$rest)*, &mut self.$name);)*
            }
        }
    };
}

per_window! { config;
    window => window: Option<Arc<Window>> = None,
    renderer => renderer: Option<Renderer> = None,
    reader => reader: Option<Reader> = None,
    scale => scale: f32 = 1.0,
    layout => layout: Layout = Layout::default(),
    hits => hits: Vec<(Rect, Hit)> = Vec::new(),
    titled => titled: String = String::new(),
    pills => pills: Vec<Rect> = Vec::new(),
    // What it wears.
    worn_for => worn_for: Option<(u64, u64)> = None,
    worn_as => worn_as: Option<Config> = None,
    worn_gen => worn_gen: u64 = 0,
    pane_looks => pane_looks: HashMap<u64, PaneLook> = HashMap::new(),
    // Its tabs, and its title bar's and sidebar's.
    tabs => tabs: Vec<Tab> = Vec::new(),
    active => active: usize = 0,
    groups => groups: crate::tab_groups::TabGroups = Default::default(),
    sidebar => sidebar: crate::tab_sidebar::Sidebar = Default::default(),
    renaming => renaming: Option<tab_names::Renaming> = None,
    tab_picker => tab_picker: Option<ui::TabPicker> = None,
    // The pointer, the keys, and what they're dragging.
    modifiers => modifiers: ModifiersState = ModifiersState::empty(),
    mouse => mouse: (f32, f32) = (0.0, 0.0),
    mouse_raw => mouse_raw: (f32, f32) = (0.0, 0.0),
    mouse_prev => mouse_prev: Option<((f32, f32), Instant)> = None,
    link => link: Option<crate::link::Link> = None,
    mouse_report => mouse_report: MouseReport = MouseReport::default(),
    selecting => selecting: bool = false,
    click_to_move => click_to_move: Option<Point> = None,
    file_over => file_over: bool = false,
    shown_drop => shown_drop: Option<attach::DropPlace> = None,
    panel_selecting => panel_selecting: bool = false,
    input_selecting => input_selecting: bool = false,
    dragging_divider => dragging_divider: Option<(Vec<bool>, ui::Rect)> = None,
    dragging_panel => dragging_panel: bool = false,
    dragging_scrollbar => dragging_scrollbar: Option<(usize, f32)> = None,
    sizing_window => sizing_window: Option<((f64, f64), PhysicalSize<u32>)> = None,
    pending_fit => pending_fit: Option<((usize, usize), Instant)> = None,
    scroll_lights => scroll_lights: HashMap<SessionId, crate::scrollbar::Light> = HashMap::new(),
    jumped => jumped: Option<(SessionId, usize, Instant)> = None,
    scroll_near => scroll_near: Option<SessionId> = None,
    clicks => clicks: (Instant, u8) = (Instant::now(), 0),
    scroll_accum => scroll_accum: f32 = 0.0,
    focused => focused: bool = true,
    caps => caps: crate::caps_lock::CapsLock = Default::default(),
    preedit => preedit: Option<Preedit> = None,
    ime_on => ime_on: bool = false,
    ime_area => ime_area: Option<Rect> = None,
    // Its frames, and the cursor's glide and blink.
    cursor_pos => cursor_pos: (f32, f32) = (0.0, 0.0),
    blink_from => blink_from: Instant = Instant::now(),
    blink_cell => blink_cell: (f32, f32) = (0.0, 0.0),
    cursor_lit => cursor_lit: bool = true,
    activity => activity: f32 = 0.0,
    last_redraw => last_redraw: Instant = Instant::now(),
    output_waiting => output_waiting: bool = false,
    seen => seen: Seen = Seen::default(),
    changed_at => changed_at: Cell<Instant> = Cell::new(Instant::now()),
    typed_at => typed_at: Option<Instant> = None,
    key_frame_due => key_frame_due: Option<Instant> = None,
    key_to_shell => key_to_shell: bool = false,
    // Its liquid and glass.
    fx => fx: Effects = Effects::new(&config.fx.palette),
    signals => signals: Signals = Signals::default(),
    progress_guess => progress_guess: ProgressGuess = ProgressGuess::default(),
    flow_time => flow_time: f32 = 0.0,
    wash => wash: [f32; 4] = [0.0; 4],
    wash_target => wash_target: [f32; 4] = [0.0; 4],
    bell_flash => bell_flash: Option<Instant> = None,
    models_moving => models_moving: bool = false,
    models_rest => models_rest: Option<Instant> = None,
    pictures_due => pictures_due: Option<Instant> = None,
    // What's over it.
    toast => toast: Option<(String, Instant)> = None,
    menu => menu: Option<SettingsMenu> = None,
    key_wait => key_wait: Option<crate::keys::Wait> = None,
    key_dialog => key_dialog: Option<KeyDialog> = None,
    find => find: Option<crate::find::Find> = None,
    find_in => find_in: Option<SessionId> = None,
    find_stale => find_stale: bool = false,
    find_at => find_at: Option<Instant> = None,
    palette => palette: Option<crate::command_palette::Palette> = None,
    history_panel => history_panel: Option<HistoryPanel> = None,
    help => help: Option<crate::help::Help> = None,
    about => about: Option<Instant> = None,
    about_cube => about_cube: Option<AboutCube> = None,
    windowing_logo => windowing_logo: Option<(u32, Arc<crate::graphics::Image>)> = None,
    command_copied => command_copied: Option<Instant> = None,
    restart_ask => restart_ask: Option<String> = None,
    update_ask => update_ask: bool = false,
    recording => recording: Option<Recording> = None,
    countdown => countdown: Option<Countdown> = None,
    // A model's file its programs asked to load, waiting for a yes.
    model_asks => model_asks: Vec<ModelAsk> = Vec::new(),
    // The assistant's panel as this window shows the conversation, which
    // is every window's.
    ai.open => ai_open: bool = false,
    ai.focus => ai_focus: bool = false,
    ai.scroll => ai_scroll: usize = 0,
    ai.selection => ai_selection: Option<(ui::Place, ui::Place)> = None,
    ai.laid => ai_laid: std::cell::RefCell<ui::PanelLaid> = Default::default(),
    ai.input_laid => ai_input_laid: std::cell::RefCell<crate::panel_input::Laid> = Default::default(),
    ai.model_pick => ai_model_pick: Option<usize> = None,
    // What its tabs use, as its card and About show it.
    resources.open => resources_open: bool = false,
    resources.hover => resources_hover: Option<(usize, Instant)> = None,
    resources.keyed => resources_keyed: Option<(usize, Instant)> = None,
    resources.card_drawn => resources_card_drawn: bool = false,
    resources.frames => resources_frames: u32 = 0,
    resources.second => resources_second: Option<Instant> = None,
    resources.fps => resources_fps: u32 = 0,
    // Last, as the rest start from it.
    config => config: Config = config,
}

impl Win {
    /// Its window's id, once it's made.
    fn id(&self) -> Option<WindowId> {
        self.window.as_ref().map(|w| w.id())
    }

    /// Whether one of its tabs holds session `id`.
    fn holds(&self, id: SessionId) -> bool {
        self.tabs.iter().any(|t| t.holds(id))
    }

    /// Its tabs.
    pub(super) fn tabs(&self) -> std::slice::Iter<'_, Tab> {
        self.tabs.iter()
    }
}

impl App {
    /// The window being handled.
    pub(super) fn here(&self) -> Option<WindowId> {
        self.window.as_ref().map(|w| w.id())
    }

    /// Every window, the one being handled first.
    pub(super) fn window_ids(&self) -> Vec<WindowId> {
        self.here().into_iter().chain(self.parked.iter().filter_map(Win::id)).collect()
    }

    /// Handles window `id` from now on: what Flow holds of the window it
    /// was handling goes aside, with any change made to its config kept
    /// first (`keep_worn`), so the other windows wear it too. False where
    /// there's no such window (one just closed).
    pub(super) fn enter(&mut self, id: WindowId) -> bool {
        if self.here() == Some(id) {
            return true;
        }
        let Some(k) = self.parked.iter().position(|w| w.id() == Some(id)) else { return false };
        self.keep_worn();
        let mut parked = std::mem::take(&mut self.parked);
        parked[k].swap(self);
        self.parked = parked;
        // The colors programs are answered in, and pictures drawn with,
        // are this window's look's.
        palette::set_ink(self.config.colors.ink());
        true
    }

    /// Handles the window last in front, where there's one.
    pub(super) fn enter_front(&mut self) {
        if let Some(front) = self.front {
            if !self.enter(front) {
                self.front = self.here();
            }
        }
    }

    /// Runs `f` in each window, then comes back to the one being handled.
    pub(super) fn each_window(&mut self, mut f: impl FnMut(&mut App)) {
        let here = self.here();
        for id in self.window_ids() {
            if self.enter(id) {
                f(self);
            }
        }
        if let Some(here) = here {
            self.enter(here);
        }
    }

    /// Runs `f` in each window but the one being handled, and comes back.
    pub(super) fn each_other_window(&mut self, mut f: impl FnMut(&mut App)) {
        let here = self.here();
        self.each_window(|app| {
            if app.here() != here {
                f(app);
            }
        });
    }

    /// Every tab, in every window.
    pub(super) fn all_tabs(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().chain(self.parked.iter().flat_map(|w| w.tabs.iter()))
    }

    /// Runs `f` in window `id` and comes back; none where there's no such
    /// window.
    pub(super) fn in_window<R>(&mut self, id: WindowId, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        let here = self.here();
        if !self.enter(id) {
            return None;
        }
        let r = f(self);
        if let Some(here) = here {
            self.enter(here);
        }
        Some(r)
    }

    /// Whether Settings is open in any window.
    pub(super) fn settings_open(&self) -> bool {
        self.menu.is_some() || self.parked.iter().any(|w| w.menu.is_some())
    }

    /// Settings opens in one window at a time: open in this one, it closes
    /// in the window it was open in before, saved as closing it saves.
    pub(super) fn settings_here(&mut self) {
        let here = self.here();
        if self.menu.is_none() || self.settings_in == here {
            return;
        }
        if let Some(was) = self.settings_in.take() {
            self.in_window(was, |app| {
                if app.menu.is_some() {
                    app.close_settings();
                    app.request_redraw();
                }
            });
        }
        self.settings_in = here;
    }

    /// Runs `f` in the window holding session `id` and comes back; none
    /// where no window holds it.
    pub(super) fn in_window_of<R>(&mut self, id: SessionId, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        if self.tabs.iter().any(|t| t.holds(id)) {
            return Some(f(self));
        }
        let there = self.parked.iter().find(|w| w.holds(id)).and_then(Win::id)?;
        let here = self.here();
        self.enter(there);
        let r = f(self);
        if let Some(here) = here {
            self.enter(here);
        }
        Some(r)
    }

    /// Hands every window's renderer the pictures gone since the last
    /// frame (`graphics::take_gone`), whose textures each lets go: the
    /// list is taken once, and any window may hold them.
    pub(super) fn hand_out_gone(&mut self) {
        let gone = crate::graphics::take_gone();
        if gone.is_empty() {
            return;
        }
        for r in self.renderer.iter_mut().chain(self.parked.iter_mut().filter_map(|w| w.renderer.as_mut())) {
            r.forget_images(&gone);
        }
    }
}

impl App {
    /// Whether any of Flow's windows has the keys.
    pub(super) fn flow_focused(&self) -> bool {
        self.focused || self.parked.iter().any(|w| w.focused)
    }

    /// Draws again each window whose assistant's panel is open, which shows
    /// the conversation every window shares.
    pub(super) fn redraw_panels(&mut self) {
        self.each_window(|app| {
            if app.ai.open {
                app.request_redraw();
            }
        });
    }

    /// Window `id` came in front of the others (it took the keys, or
    /// opened): first in `stacking`.
    pub(super) fn raise(&mut self, id: WindowId) {
        self.stacking.retain(|w| *w != id);
        self.stacking.insert(0, id);
    }

    /// Flow's windows but the one being handled that show (not put away,
    /// minimized or closing), the one last in front first, as `stacking`
    /// has them, and any it hasn't heard of after.
    pub(super) fn other_windows(&self) -> Vec<(WindowId, Arc<Window>)> {
        let rank = |id: &WindowId| self.stacking.iter().position(|w| w == id).unwrap_or(usize::MAX);
        let mut others: Vec<(WindowId, Arc<Window>)> = self
            .parked
            .iter()
            .filter_map(|w| w.window.clone())
            .filter(|w| !self.closing.contains(&w.id()) && w.is_visible() != Some(false) && w.is_minimized() != Some(true))
            .map(|w| (w.id(), w))
            .collect();
        others.sort_by_key(|(id, _)| rank(id));
        others
    }

    /// Whether the window being handled is the one last in front.
    pub(super) fn is_front(&self) -> bool {
        self.front.is_none() || self.front == self.here()
    }
}

impl App {
    /// A session in this window woke Flow with output: the window draws
    /// again, or under a cap, at its next frame.
    pub(super) fn woken(&mut self) {
        self.find_stale = self.find.is_some();
        // Under a cap, output that comes too soon waits for its frame.
        match self.frame_interval() {
            Some(interval) if self.last_redraw.elapsed() < interval => {
                self.output_waiting = true;
                self.changed_at.set(Instant::now());
            }
            _ => self.request_redraw(),
        }
    }
}

impl App {
    /// Quits Flow, every window's Settings saved first.
    pub(super) fn quit(&mut self, el: &ActiveEventLoop) {
        self.each_window(|app| app.close_settings());
        el.exit();
    }

    /// Closes the window being handled (its close box, or the system's
    /// close), asking first while something runs in one of its tabs, as
    /// closing a tab does: a toast, and the same close within
    /// `CONFIRM_WINDOW` ends it. The last window quits Flow at once, as
    /// Flow always has, keeping its tabs for the next start.
    pub(super) fn close_window_asking(&mut self, el: &ActiveEventLoop) {
        let Some(id) = self.here() else { return };
        if self.parked.is_empty() {
            self.quit(el);
            return;
        }
        let labels = self.tab_labels();
        let busy = self.tabs.iter().enumerate().find_map(|(i, t)| {
            let running: Vec<String> = t.panes.iter().filter_map(|p| p.session.busy_with()).collect();
            (!running.is_empty()).then(|| (labels.get(i).map(|l| l.label.clone()).unwrap_or_default(), running))
        });
        let what = CloseOf::Window(id);
        let asked = self.close_asked.take().is_some_and(|(was, at)| was == what && at.elapsed() < CONFIRM_WINDOW);
        if let Some((name, running)) = busy.filter(|_| !asked) {
            self.close_asked = Some((what, Instant::now()));
            let words = match running.iter().find(|c| !c.is_empty()) {
                Some(command) => tf("toast.close_window_running", &[("tab", &name), ("command", command)]),
                None => tf("toast.close_window_busy", &[("tab", &name)]),
            };
            self.show_toast(words);
            self.request_redraw();
            return;
        }
        self.close_window(el);
    }

    /// Closes the window being handled once the events being handled are
    /// done, hiding it now; the last quits Flow.
    pub(super) fn close_window(&mut self, el: &ActiveEventLoop) {
        let Some(id) = self.here() else { return };
        if self.parked.is_empty() {
            self.quit(el);
            return;
        }
        if !self.closing.contains(&id) {
            self.closing.push(id);
        }
        if let Some(w) = &self.window {
            w.set_visible(false);
        }
    }

    /// Whether the window being handled is to close.
    pub(super) fn closing_here(&self) -> bool {
        self.here().is_some_and(|id| self.closing.contains(&id))
    }

    /// Closes the windows `close_window` noted: each one's Settings saved,
    /// what it wears kept, its tabs ended, then it goes (its renderer before
    /// its window). True where that was the last, and Flow quits.
    pub(super) fn close_windows(&mut self, el: &ActiveEventLoop) -> bool {
        while !self.closing.is_empty() {
            // Those still to close stay in the list, so none is the one
            // that comes in front while another stays open.
            let id = self.closing.remove(0);
            if !self.enter(id) {
                continue;
            }
            self.close_settings();
            self.keep_worn();
            let open: Vec<WindowId> = self.parked.iter().filter_map(Win::id).collect();
            let Some(other) = next_in_front(&self.stacking, &open, &self.closing) else {
                self.quit(el);
                return true;
            };
            // Dropping the sessions ends the shells; their exit events then
            // find no tab.
            for tab in std::mem::take(&mut self.tabs) {
                for pane in &tab.panes {
                    self.job_lost(pane.session.id);
                }
            }
            self.enter(other);
            if let Some(k) = self.parked.iter().position(|w| w.id() == Some(id)) {
                let mut gone = self.parked.remove(k);
                gone.reader = None;
                gone.renderer = None;
                gone.window = None;
            }
            if self.front == Some(id) {
                self.front = Some(other);
            }
            // The window dropped down gone, none is.
            if self.hotkey.window == Some(id) {
                self.hotkey.window = None;
                self.hotkey.dropped = false;
                self.hotkey.down_at = None;
                self.hotkey.slide = None;
                self.hotkey.unfocused.clear();
            }
            if self.settings_in == Some(id) {
                self.settings_in = None;
            }
            self.stacking.retain(|w| *w != id);
            if self.drag_over.as_ref().is_some_and(|o| o.window == id) {
                self.drag_over = None;
            }
        }
        false
    }
}

/// What a new window starts with.
pub(super) enum NewWith {
    /// A tab of Settings' shell, in this folder where there's one.
    Shell(Option<std::path::PathBuf>),
    /// Tabs taken out of another window.
    Tabs(crate::tab_groups::Taken<Tab>),
    /// A window's tabs as `tabs.json` kept them.
    Kept(crate::config::OpenWindowTabs),
}

/// How far into a window's title bar, from its outside's top, a screen
/// must hold it for a place `tabs.json` kept to stand: where it can be
/// taken hold of and moved.
const HOLD_AT: i32 = 8;

/// The window that comes in front as the one in front closes: of those
/// still `open`, the one last in front before it, as `stacking` has them,
/// any it hasn't heard of after; one also `closing` only where every one
/// is. None where no window is left, and Flow quits.
pub(super) fn next_in_front(stacking: &[WindowId], open: &[WindowId], closing: &[WindowId]) -> Option<WindowId> {
    let rank = |id: &WindowId| (closing.contains(id), stacking.iter().position(|w| w == id).unwrap_or(usize::MAX));
    open.iter().copied().min_by_key(rank)
}

/// How much of a window's width a screen must hold at its title bar, at
/// least, for a place kept to stand.
const HOLD_WIDTH: i32 = 64;

/// Whether a window `width` pixels wide whose outside's top left is at
/// (`x`, `y`) has its title bar on one of `screens`, enough of it to take
/// hold of: a place `tabs.json` kept is taken only then, since a screen
/// it was on may be gone. Else the system places the window. Where the
/// system lists no screens, as the Mac does while its displays sleep
/// (winit's are the active ones), the place can't be checked and stands.
pub(super) fn on_a_screen(x: i32, y: i32, width: u32, screens: &[crate::hotkey::Rect]) -> bool {
    if screens.is_empty() {
        return true;
    }
    let row = y + HOLD_AT;
    let (left, right) = (x as i64, x as i64 + width as i64);
    screens.iter().any(|s| {
        let (top, bottom) = (s.y, s.y + s.height as i32);
        let held = right.min(s.x as i64 + s.width as i64) - left.max(s.x as i64);
        row >= top && row < bottom && held >= (HOLD_WIDTH as i64).min(width as i64)
    })
}

impl App {
    /// This window's size and place, for `tabs.json`: none for a window in
    /// full screen or dropped down, which comes back at Settings' size
    /// where the system puts it, as it was before it went there.
    pub(super) fn window_kept(&self) -> Option<crate::config::OpenWindow> {
        let w = self.window.as_ref()?;
        if w.fullscreen().is_some() || self.dropped_here() {
            return None;
        }
        let size = w.inner_size().to_logical::<f64>(w.scale_factor());
        let place = w.outer_position().ok();
        Some(crate::config::OpenWindow {
            width: size.width.round(),
            height: size.height.round(),
            x: place.map(|p| p.x),
            y: place.map(|p| p.y),
            maximized: w.is_maximized(),
        })
    }

    /// A window as `tabs.json` kept it: its size in points (Settings' where
    /// none was kept), its place where a screen still holds it
    /// (`on_a_screen`), and whether it was maximized.
    pub(super) fn window_as_kept(&self, kept: Option<crate::config::OpenWindow>, el: &ActiveEventLoop) -> ((f64, f64), Option<PhysicalPosition<i32>>, bool) {
        let standing = (self.config.window.width as f64, self.config.window.height as f64);
        let Some(kept) = kept else { return (standing, None, false) };
        let size = match kept.width >= MIN_WINDOW.0 as f64 && kept.height >= MIN_WINDOW.1 as f64 {
            true => (kept.width, kept.height),
            false => standing,
        };
        let screens: Vec<crate::hotkey::Rect> = el
            .available_monitors()
            .map(|m| crate::hotkey::Rect { x: m.position().x, y: m.position().y, width: m.size().width, height: m.size().height })
            .collect();
        // Its width in pixels on the screen it was on, near enough: the
        // first screen's scale.
        let scale = el.primary_monitor().or_else(|| el.available_monitors().next()).map_or(1.0, |m| m.scale_factor());
        let width = (size.0 * scale).round() as u32;
        let place = match (kept.x, kept.y) {
            (Some(x), Some(y)) if on_a_screen(x, y, width, &screens) => Some(PhysicalPosition::new(x, y)),
            _ => None,
        };
        (size, place, kept.maximized)
    }

    /// At a start, Flow's other windows as `tabs.json` kept them, each
    /// opened with its tabs; then the first, which was last in front, is
    /// brought in front again with the keys.
    pub(super) fn open_kept_windows(&mut self, el: &ActiveEventLoop, windows: Vec<crate::config::OpenWindowTabs>) {
        let Some(first) = self.here() else { return };
        if windows.is_empty() {
            return;
        }
        for kept in windows {
            let (size, place, _) = self.window_as_kept(kept.window, el);
            self.new_window(el, size, place, NewWith::Kept(kept));
        }
        if self.enter(first) {
            self.front = Some(first);
            if let Some(w) = self.window.clone() {
                w.focus_window();
            }
        }
    }

    /// Where a window opened from the one being handled goes: as big as it,
    /// set down and right of it by a title bar's height (none where the
    /// system places windows itself, as Wayland does).
    pub(super) fn beside_here(&self) -> ((f64, f64), Option<PhysicalPosition<i32>>) {
        let Some(w) = &self.window else { return ((self.config.window.width as f64, self.config.window.height as f64), None) };
        let scale = w.scale_factor();
        let size = w.inner_size().to_logical::<f64>(scale);
        let step = (ui::TITLE_HEIGHT as f64 * scale).round() as i32;
        let place = w.outer_position().ok().map(|p| PhysicalPosition::new(p.x + step, p.y + step));
        ((size.width, size.height), place)
    }

    /// New Window (⌘N, Ctrl+Shift+N): beside this one, with a tab of
    /// Settings' shell in the folder of the tab in front here.
    pub(super) fn new_window_by_key(&mut self, el: &ActiveEventLoop) {
        let (size, place) = self.beside_here();
        let profile = self.default_profile();
        let cwd = self.session().and_then(|s| Self::folder_of(s, &self.profiles[profile]));
        self.new_window(el, size, place, NewWith::Shell(cwd));
    }

    /// Move Tab to New Window, and a tab's or a group's menu's Move to New
    /// Window: what's `moving` goes into a window of its own beside this
    /// one, still running. Not a window's every tab, which would only move
    /// the window.
    pub(super) fn move_to_new_window(&mut self, el: &ActiveEventLoop, moving: crate::tab_groups::Moving) {
        let all = match moving {
            crate::tab_groups::Moving::Tab(_) => self.tabs.len() <= 1,
            crate::tab_groups::Moving::Group(id) => self.tabs.iter().all(|t| t.group == Some(id)),
        };
        if all {
            self.show_toast(t("toast.only_tab"));
            self.request_redraw();
            return;
        }
        let (size, place) = self.beside_here();
        let Some(taken) = self.take_out_tabs(moving) else { return };
        self.new_window(el, size, place, NewWith::Tabs(taken));
    }

    /// Takes what's `moving` out of this window's tabs for another, its look
    /// kept first. A tab leaving its group alone keeps the look the group
    /// gave it, as its own; the tab in front stays in front where it's
    /// still here.
    pub(super) fn take_out_tabs(&mut self, moving: crate::tab_groups::Moving) -> Option<crate::tab_groups::Taken<Tab>> {
        self.keep_worn();
        if let crate::tab_groups::Moving::Tab(i) = moving {
            if let Some(theme) = self.tabs.get(i).and_then(|t| self.group_theme(t)).map(str::to_string) {
                let tab = &mut self.tabs[i];
                for p in 0..tab.panes.len() {
                    if tab.look_of(p) == (None, None) {
                        match p == tab.focus {
                            true => tab.look = Some(theme.clone()),
                            false => tab.panes[p].look = Some(theme.clone()),
                        }
                    }
                }
            }
        }
        let front = self.tabs.get(self.active).map(|t| t.id);
        let taken = self.groups.take_out(&mut self.tabs, moving)?;
        // What pointed at a tab by its place, or at a session gone from here.
        self.resources.hover = None;
        self.resources.keyed = None;
        if self.find_in.is_some_and(|s| !self.tabs.iter().any(|t| t.holds(s))) {
            self.find = None;
            self.find_in = None;
        }
        self.pane_looks.clear();
        if !self.tabs.is_empty() {
            let i = self.tabs.iter().position(|t| Some(t.id) == front).unwrap_or(self.active.min(self.tabs.len() - 1));
            self.active = i;
            self.select_tab(i);
        }
        self.request_redraw();
        Some(taken)
    }

    /// Puts tabs taken out of another window in this one's, just before
    /// tab `before` (the end where none), joining group `join` where they
    /// land beside it (`TabGroups::put_in`), and brings the first to the
    /// front. Each keeps its number where none here has it, else takes the
    /// lowest free; its shells are sized to this window.
    pub(super) fn put_in_tabs(&mut self, mut taken: crate::tab_groups::Taken<Tab>, before: Option<usize>, join: Option<u64>) {
        self.keep_worn();
        let label = |app: &App, t: &Tab| app.profiles.get(t.profile()).map(|p| p.label.clone()).unwrap_or_default();
        let mut numbers: Vec<(String, usize)> = self.tabs.iter().map(|t| (label(self, t), t.number)).collect();
        for tab in &mut taken.tabs {
            let shell = label(self, tab);
            let used: Vec<usize> = numbers.iter().filter(|(l, _)| *l == shell).map(|(_, n)| *n).collect();
            if tab.number == 0 || used.contains(&tab.number) {
                tab.number = free_number(&used);
            }
            numbers.push((shell, tab.number));
        }
        let at = self.groups.put_in(&mut self.tabs, taken, before, join);
        self.pane_looks.clear();
        self.worn_for = None;
        self.select_tab(at);
        self.give_inks();
        self.relayout();
        self.request_redraw();
    }

    /// Opens a window, `size` in points, at `place` where given (else where
    /// the system puts it), with what `with` says in it, in front. Flow
    /// handles it from now on; the window it came from closes where no tab
    /// is left in it.
    pub(super) fn new_window(&mut self, el: &ActiveEventLoop, size: (f64, f64), place: Option<PhysicalPosition<i32>>, with: NewWith) {
        let from = self.here();
        self.keep_worn();
        let mut win = Win::fresh(self.user.clone());
        win.swap(self);
        self.parked.push(win);
        palette::set_ink(self.config.colors.ink());
        if let Err(err) = self.open_window(el, size, place) {
            log::error!("couldn't open a window: {err:#}");
            // Back as it was, with the tabs it was to take.
            let mut back = self.parked.pop().expect("the window it came from");
            back.swap(self);
            drop(back);
            palette::set_ink(self.config.colors.ink());
            if let NewWith::Tabs(taken) = with {
                self.put_in_tabs(taken, None, None);
            }
            self.show_toast(tf("toast.no_window", &[("error", &format!("{err:#}"))]));
            self.request_redraw();
            return;
        }
        match with {
            NewWith::Shell(cwd) => self.open_tab_at(self.default_profile(), None, None, cwd),
            NewWith::Tabs(taken) => self.put_in_tabs(taken, None, None),
            NewWith::Kept(kept) => {
                if kept.window.is_some_and(|w| w.maximized) {
                    if let Some(w) = &self.window {
                        w.set_maximized(true);
                    }
                }
                if !self.reopen(&kept) {
                    self.open_tab(self.default_profile());
                }
            }
        }
        self.front = self.here();
        if let Some(id) = self.front {
            self.raise(id);
        }
        self.window_opened();
        if let Some(w) = self.window.clone() {
            w.focus_window();
        }
        // The window it came from, left with no tab, closes.
        if let Some(from) = from {
            let here = self.here();
            if self.enter(from) {
                if self.tabs.is_empty() {
                    self.close_window(el);
                }
                if let Some(here) = here {
                    self.enter(here);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::Rect;

    fn screen(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect { x, y, width, height }
    }

    #[test]
    fn the_window_in_front_before_comes_in_front_as_the_one_in_front_closes() {
        let [a, b, c, d] = [1u64, 2, 3, 4].map(WindowId::from);
        // `a` closing, `c` was in front before it, though `b` is parked first.
        assert_eq!(next_in_front(&[a, c, b], &[b, c], &[]), Some(c));
        // One Flow never saw come in front goes after those it did.
        assert_eq!(next_in_front(&[a, c], &[d, c], &[]), Some(c));
        assert_eq!(next_in_front(&[a], &[d], &[]), Some(d));
        // One closing too comes in front only where every other is.
        assert_eq!(next_in_front(&[a, c, b], &[b, c], &[c]), Some(b));
        assert_eq!(next_in_front(&[a, c, b], &[b, c], &[b, c]), Some(c));
        // None left: Flow quits.
        assert_eq!(next_in_front(&[a], &[], &[]), None);
    }

    #[test]
    fn a_place_kept_stands_only_where_a_screen_holds_its_title_bar() {
        let screens = [screen(0, 0, 2560, 1440), screen(2560, 200, 1920, 1080)];
        // On the first screen, and on the second, beside it and lower.
        assert!(on_a_screen(100, 100, 1200, &screens));
        assert!(on_a_screen(3000, 300, 1200, &screens));
        // Its title bar above the second screen's top, though beside the
        // first: that's the gap above the second, which no screen holds.
        assert!(!on_a_screen(3000, 100, 1200, &screens));
        // Off every screen: a screen it was on is gone.
        assert!(!on_a_screen(5000, 100, 1200, &screens));
        assert!(!on_a_screen(100, 2000, 1200, &screens));
        // Mostly off the left edge, but a hand's width of its bar left on.
        assert!(on_a_screen(-1100, 100, 1200, &screens));
        assert!(!on_a_screen(-1150, 100, 1200, &screens));
        // Its top just above a screen: its bar's top row is on it.
        assert!(on_a_screen(100, -4, 1200, &screens));
        assert!(!on_a_screen(100, -20, 1200, &screens));
        // No screen listed, as while the Mac's displays sleep: it stands.
        assert!(on_a_screen(100, 100, 1200, &[]));
    }
}
