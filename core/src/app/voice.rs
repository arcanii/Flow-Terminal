//! Voice mode in the window (`docs/design/voice-mode.md`; what decides
//! without one is `crate::voice`): flow-listen kept as Flow's child while
//! it's on, the words it hears put in the panel's input and sent after a
//! pause, the replies read aloud by flow-say, a card's question asked and
//! its yes or no heard (high risk's twice), dictation at the input's caret,
//! a reply's reading stopped by what's said over it, each person's voice
//! learned as a voice profile and the one in use listened for alone
//! (`voice.listen` "mine"), switched by voice and another voice asked
//! about (`docs/design/voice-profiles.md`), and the stops: put away, the
//! screen locked, nobody speaking, the microphone's errors.

use std::collections::VecDeque;

use winit::keyboard::PhysicalKey;

use super::*;
use crate::voice::profiles::{self, Profiles, SpokenBy, SwitchAsk, Who};
use crate::voice::{self as listen, Asking, Meant, Next, Purpose, ReadOver, Told};

/// How often the screen's lock is looked at while voice mode is on.
const LOCK_EVERY: Duration = Duration::from_secs(1);

/// How long after a reply's piece ends what's heard may still be its echo:
/// the room's last of it, and flow-listen's pause that ends the turn.
const ECHO_AFTER: Duration = Duration::from_secs(3);

/// How long the microphone is given to settle, opened or closed, before
/// Flow begins to read: Bluetooth headphones switch to a headset's sound
/// as their microphone opens, and back as it closes, cutting what's
/// playing for a moment, which cut the start of replies (found with
/// AirPods on 2026-12-19). And how long a piece waits for it at most.
const MIC_SETTLE: Duration = Duration::from_millis(600);
const MIC_WAIT: Duration = Duration::from_millis(2500);

/// A working microphone's exact silence, as Bluetooth headphones give
/// while they switch (which ended voice mode twice, on AirPods, on
/// 2026-12-19): how long Flow waits before listening again, and how many
/// such in a row it takes before it's the error it says it is.
const SILENCE_PAUSE: Duration = Duration::from_secs(1);
const SILENCES: u8 = 3;

/// How often Flow hears itself through an output before it no longer
/// listens while it reads there, which a toast says: twice, so a word of the
/// user's that's like Flow's once (on headphones, which can't echo) doesn't
/// end it; a long echo counts as both (`voice::surely_echo`).
const ECHO_STRIKES: u8 = 2;

/// How long a card's question waits, once the reply before it has been
/// read, for a turn still being heard over that reply.
const TURN_WAIT: Duration = Duration::from_secs(6);

/// How long Hold to Talk's key, let go, keeps listening for speech that
/// hasn't begun or ended yet; and how long a call of Flow's name alone
/// lets the next turn go without one.
const TALK_ENDING: Duration = Duration::from_millis(1500);
const CALLED_FOR: Duration = Duration::from_secs(10);

/// How long the strip says a voice that wasn't the user's was left.
const NOT_MINE_SHOWN: Duration = Duration::from_secs(3);

/// How long dictation's key, let go during a turn, waits for that turn's
/// words before it gives up on them.
const DICTATION_ENDING: Duration = Duration::from_secs(10);

/// The numbers given each flow-listen started and each piece read, never
/// used twice, so what one stopped says can't be taken for the next's.
static NUMBERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_number() -> u64 {
    NUMBERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// flow-listen serving Flow, and what voice mode is doing.
pub(super) struct Voice {
    listener: listen::Listener,
    /// The number its events carry.
    number: u64,
    /// The window whose panel it hears for.
    window: Option<WindowId>,
    /// Voice mode is on; else flow-listen runs for dictation alone.
    mode: bool,
    /// The model's loaded; or, before, the bytes to fetch and how far the
    /// fetch has got.
    ready: bool,
    missing: Option<u64>,
    fetching: Option<(u64, u64)>,
    /// What flow-listen was last asked to listen for, until it's heard or
    /// held.
    asked: Option<Purpose>,
    /// A hold sent, until flow-listen says the microphone closed: no listen
    /// is asked meanwhile.
    holding: bool,
    /// The microphone, as flow-listen says; someone speaking; the turn
    /// ended and being made text; how loud it is.
    open: bool,
    speech: bool,
    hearing: bool,
    level: f32,
    /// When words were last heard into the input, to be sent after
    /// `voice.send_after`.
    heard: Option<Instant>,
    /// The user kept the words, or is typing: the microphone's held until
    /// the input's sent or emptied.
    kept: bool,
    /// What waits to be read aloud, and what's being read.
    to_say: VecDeque<Piece>,
    speaking: Option<(u64, Piece, listen::Speaker)>,
    /// When the piece being read began, for how much of it can have been read.
    began: Instant,
    /// When the microphone last opened or closed, and since when the next
    /// piece has waited for it to settle (`speak_next`).
    mic_since: Instant,
    mic_wait: Option<Instant>,
    /// Someone's been heard since flow-listen started, so the microphone
    /// works: its exact silence then is a hiccup (Bluetooth headphones
    /// switching to a headset's sound give a moment of it), listened
    /// through again after `SILENCE_PAUSE`, up to `SILENCES` in a row.
    sounded: bool,
    silences: u8,
    /// flow-listen plays Flow's speech (`Told::Ready`'s `plays`), taking it
    /// out of what it hears: replies are read through it.
    plays: bool,
    listen_after: Option<Instant>,
    talk: Talk,
    /// When Flow was last called by its name alone ("Flow."), in
    /// `voice.listen` "name": the next turn, within `CALLED_FOR`, needs no
    /// name of its own.
    called_at: Option<Instant>,
    /// The turn being heard began as Flow read a reply, in "name" mode,
    /// where only its name stops the reading, once heard.
    over_pending: bool,
    /// The turn being heard began as Flow read where speaking can't stop
    /// it (an output it hears itself through, Speak to interrupt off, a
    /// high-risk card's question): what it says goes nowhere, since it may
    /// be Flow's own voice, and was never meant as a message.
    deaf: bool,
    /// The system's output the last piece began on (`sound::output_name`),
    /// which `App::voice_echoed` may name.
    output: Option<String>,
    /// The turn being heard began as Flow read where it may be spoken over:
    /// the reading goes on until its words are understood.
    over: Option<Over>,
    /// Since when speech has been heard over the reading going on, and
    /// whether it went on so long that it's the reading itself
    /// (`voice::FILLED`): the microphone's then closed until it's done.
    over_since: Option<Instant>,
    filled: bool,
    /// A reading stopped by the user's voice, in "mine" mode, until what
    /// they said is heard: where that's nothing, it's read on.
    cut: Option<Cut>,
    /// The reply's piece read last, and when it ended, on which output:
    /// its echo may still be heard as the next begins, or just after.
    last_read: Option<(String, Instant, Option<String>)>,
    /// The conversation's entries read up to.
    read_to: usize,
    /// The card being answered by voice.
    asking: Option<Ask>,
    /// Since when nobody has spoken while it listened for a turn.
    quiet_since: Instant,
    dictate: Dictation,
    /// When dictation was last used, for flow-listen kept for it alone.
    used: Instant,
    locked_at: Instant,
    /// flow-say missing or failing told once.
    say_told: bool,
    /// flow-listen has the voice model, which tells voices apart, and the
    /// fetch going on is its.
    voices: bool,
    fetching_voices: bool,
    /// Why the voice model wouldn't fetch or load, for the strip.
    voices_trouble: Option<&'static str>,
    /// The listen asked for voiceprints: what it hears is weighed by whose
    /// voice it's in.
    asked_voices: bool,
    /// Flow learning a voice, sentence by sentence.
    learning: Option<Learning>,
    /// A switch of voice profile asked for, waiting for its phrase to be
    /// said back.
    switching: Option<Switching>,
    /// Another voice asked about ("who is speaking?"), waiting for the
    /// answer.
    who: Option<WhoAsk>,
    /// When another voice may be asked about.
    who_asks: profiles::WhoAsks,
    /// The turn being heard began as Flow read, in "mine" mode: the reading
    /// stops once its voice is the user's, by its first voiceprint or, for
    /// a turn too short for one, by its last.
    mine_pending: bool,
    /// When a turn not in the user's voice was last left, for the strip.
    not_mine_at: Option<Instant>,
    /// How the words in the input came, and under whose voice profile,
    /// told the assistant as they're sent.
    spoken: Option<listen::Said>,
    spoken_by: Option<SpokenBy>,
    /// Voice mode ending, asked by voice.
    ending: Ending,
    /// The voice settings last told the assistant (`settings_told`).
    told: String,
}

/// Flow learning a voice: whose, the voiceprints of the sentences read so
/// far, what the last one lacked (the strip's words), and how many in a
/// row were unlike those before; a second starts it over, since the first
/// may have been someone else.
struct Learning {
    learn: Learn,
    prints: Vec<Vec<f32>>,
    note: Option<&'static str>,
    unlike: u8,
}

/// Whose voice is learned.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Learn {
    /// The first, as Only my voice comes on with none: "Me".
    First,
    /// A new profile, by the name typed in Settings.
    New(String),
    /// Profile `i`, afresh.
    Again(usize),
}

impl Learning {
    fn new(learn: Learn) -> Self {
        Self { learn, prints: Vec::new(), note: None, unlike: 0 }
    }
}

/// A switch of voice profile: the one named (none: whoever's voice it
/// is), the profile in use reconfirmed (its bar Voice match's), the phrase
/// to say back, how many times it was said in another voice, since when
/// its prompt was read, and the words of a turn that waited for it.
struct Switching {
    to: Option<usize>,
    reconfirm: bool,
    phrase: String,
    tries: u8,
    since: Instant,
    waiting: Option<Unclaimed>,
}

/// Another voice asked about: what it said, waiting until it's settled
/// whose it is, the profile it sounded like, since when, and whether Flow
/// has asked a second time.
struct WhoAsk {
    unclaimed: Unclaimed,
    like: Option<usize>,
    since: Instant,
    again: bool,
}

/// A turn that waits for whose it is: its words and voiceprints.
struct Unclaimed {
    text: String,
    prints: Vec<Vec<f32>>,
}

/// A piece read aloud: its words, and whether it's a card's question,
/// which may be answered once it's been read in full.
#[derive(Debug, Clone)]
struct Piece {
    text: String,
    question: bool,
}

/// A reading that goes on while someone's heard over it: what Flow has
/// read meanwhile, to be told from what's heard, and whether it's a card's
/// question, what's heard being its answer.
struct Over {
    read: ReadOver,
    question: bool,
}

/// A reply's reading that someone spoke over: what was being read, to be
/// told from what's heard, the pieces to read again where it was Flow
/// itself, and the output it was read on.
struct Cut {
    said: String,
    pieces: Vec<Piece>,
    output: Option<String>,
}

/// A card being answered by voice.
pub(super) struct Ask {
    /// Its entry in the conversation.
    entry: usize,
    asking: Asking,
    /// Flow's own words of the question last asked, for the strip.
    words: String,
    /// When its question was read in full; none while it's being read.
    read: Option<Instant>,
    /// Left to the card's keys and clicks.
    left: bool,
    /// Spoken over as its question was read: what Flow had read of it, to
    /// tell the answer from its echo.
    spoken_over: Option<String>,
}

/// Hold to Talk's key (`voice.listen` "key").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Talk {
    Up,
    Held(PhysicalKey),
    /// Let go: the turn it began is still heard, until `TALK_ENDING` with
    /// nobody speaking or `DICTATION_ENDING` in all.
    Ending(Instant),
}

/// Dictation, as asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dictation {
    Off,
    /// `/dictate`, or the palette: one turn.
    Once,
    /// Its key held, by the key.
    Held(PhysicalKey),
    /// Its key let go during a turn: that turn's words still go in.
    Ending(Instant),
}

/// Voice mode ending, asked by voice (`docs/design/voice-mode.md`,
/// "Turning it off by voice").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    No,
    /// The assistant's `end_voice_mode`: once its reply has been read.
    AfterReply,
    /// "Voice mode off." being said: voice mode ends once it's been read.
    Saying,
}

impl Voice {
    /// Whether a card's question, next to be read, waits: what was said over
    /// the reply before it is still being heard, and a yes to the question
    /// would be taken for more of that turn (on speakers, Flow's own voice
    /// is one until it pauses).
    fn waits_for_turn(&self) -> bool {
        self.speaking.is_none()
            && self.to_say.front().is_some_and(|p| p.question)
            && self.over.as_ref().is_some_and(|over| !over.question)
            && self.last_read.as_ref().is_some_and(|(_, at, _)| at.elapsed() < TURN_WAIT)
    }

    fn dictating(&self) -> bool {
        self.dictate != Dictation::Off
    }

    /// Dictation's key, while it's held.
    pub(super) fn held_key(&self) -> Option<PhysicalKey> {
        match self.dictate {
            Dictation::Held(key) => Some(key),
            _ => None,
        }
    }
}

impl App {
    /// Why voice can't run in this Flow, in words; none where it can.
    fn voice_refused(&self) -> Option<&'static str> {
        if self.snapshot.is_some() {
            Some("voice.refused.snapshot")
        } else if self.platform.elevated() {
            Some("voice.refused.elevated")
        } else if self.guest() {
            Some("voice.refused.guest")
        } else {
            None
        }
        .map(t)
    }

    /// Whether voice mode is on.
    pub(super) fn voice_on(&self) -> bool {
        self.voice.as_ref().is_some_and(|v| v.mode)
    }

    /// Voice mode on, or off: the button, `/talk`, the key, the palette.
    pub(super) fn toggle_voice(&mut self) {
        if self.voice_on() {
            self.stop_voice(Some("voice.off"));
        } else {
            self.start_voice();
        }
    }

    /// Starts flow-listen serving Flow where it isn't yet: false, saying
    /// why, where it can't.
    fn start_listener(&mut self) -> bool {
        if self.voice.is_some() {
            return true;
        }
        if let Some(why) = self.voice_refused() {
            self.show_toast(why);
            return false;
        }
        let Some(program) = listen::installed(listen::LISTEN, &crate::apps::dir()) else {
            self.ai.open = true;
            self.ai.entries.push(Entry::Notice(t("voice.no_listen").into()));
            self.relayout();
            return false;
        };
        self.read_voice_profiles();
        let waker = self.waker.clone();
        let number = next_number();
        let listener = match listen::Listener::start(&program, &self.config.voice.model, move |told| waker.send(UserEvent::Voice(number, told))) {
            Ok(listener) => listener,
            Err(why) => {
                log::warn!("couldn't start {}: {why}", program.display());
                self.show_toast(tf("voice.error.start", &[("error", &why)]));
                return false;
            }
        };
        let now = Instant::now();
        self.voice = Some(Voice {
            listener,
            number,
            window: self.here(),
            mode: false,
            ready: false,
            missing: None,
            fetching: None,
            asked: None,
            holding: false,
            open: false,
            speech: false,
            hearing: false,
            level: 0.0,
            heard: None,
            kept: false,
            to_say: VecDeque::new(),
            speaking: None,
            began: now,
            mic_since: now,
            mic_wait: None,
            sounded: false,
            silences: 0,
            plays: false,
            listen_after: None,
            talk: Talk::Up,
            called_at: None,
            over_pending: false,
            deaf: false,
            output: None,
            over: None,
            over_since: None,
            filled: false,
            cut: None,
            last_read: None,
            read_to: self.ai.entries.len(),
            asking: None,
            quiet_since: now,
            dictate: Dictation::Off,
            used: now,
            locked_at: now,
            say_told: false,
            voices: false,
            fetching_voices: false,
            voices_trouble: None,
            asked_voices: false,
            learning: None,
            switching: None,
            who: None,
            who_asks: profiles::WhoAsks::default(),
            mine_pending: false,
            not_mine_at: None,
            spoken: None,
            spoken_by: None,
            ending: Ending::No,
            told: String::new(),
        });
        true
    }

    /// Voice mode on: the panel opens, flow-listen starts (or takes up
    /// dictation's), and the assistant is told the user speaks.
    fn start_voice(&mut self) {
        if !self.start_listener() {
            return;
        }
        let entries = self.ai.entries.len();
        let here = self.here();
        // Each time it comes on, every output is listened over again.
        self.voice_echoed.clear();
        if let Some(v) = self.voice.as_mut() {
            v.mode = true;
            v.window = here;
            v.read_to = entries;
            v.quiet_since = Instant::now();
            v.ending = Ending::No;
            v.told = listen::settings_told(&self.config.voice, self.voice_profiles.in_use_name());
            // Asked about every voice afresh each time it comes on.
            v.who_asks = profiles::WhoAsks::default();
        }
        log::info!("voice mode on");
        if listen::installed(listen::SAY, &crate::apps::dir()).is_none() {
            self.show_toast(t("voice.no_say"));
        }
        if !self.ai.open {
            self.ai.open = true;
            self.relayout();
        }
        self.ai.focus = true;
        self.agent.configure(self.agent_settings());
        self.request_redraw();
    }

    /// Voice mode off, and flow-listen with it, saying `why` where given.
    pub(super) fn stop_voice(&mut self, why: Option<&str>) {
        let Some(v) = self.voice.take() else { return };
        let mode = v.mode;
        // Dropped: flow-say stopped, flow-listen's input closed.
        drop(v);
        if mode {
            log::info!("voice mode off{}", why.map(|why| format!(" ({why})")).unwrap_or_default());
            self.agent.configure(self.agent_settings());
        }
        if let Some(why) = why {
            self.show_toast(t(why));
        }
        self.request_redraw();
    }

    /// flow-listen started again, with another model, where it runs: voice
    /// mode stays on.
    pub(super) fn restart_listener(&mut self) {
        let Some(v) = self.voice.take() else { return };
        let mode = v.mode;
        drop(v);
        if mode {
            self.start_voice();
        }
    }

        /// The window voice hears for, for its events and its tending.
    pub(super) fn voice_window(&self) -> Option<WindowId> {
        self.voice.as_ref().and_then(|v| v.window)
    }

    /// Esc in the panel, first of what it does there: stops what Flow is
    /// reading; else, with the model's question up, Not now. True where it
    /// took the key.
    pub(super) fn voice_escape(&mut self) -> bool {
        let Some(v) = self.voice.as_mut() else { return false };
        if v.speaking.is_some() || !v.to_say.is_empty() || v.cut.is_some() {
            v.to_say.clear();
            v.speaking = None;
            v.cut = None;
            // A switch or who's speaking, given up with what Flow said of it.
            (v.switching, v.who) = (None, None);
            if let Some(ask) = v.asking.as_mut() {
                ask.left = true;
            }
            self.request_redraw();
            return true;
        }
        if self.voice_asks_fetch() {
            self.voice_fetch(false);
            return true;
        }
        false
    }

    /// Esc where nothing else in the panel took it: voice mode ends.
    pub(super) fn voice_escape_last(&mut self) -> bool {
        if self.voice_on() {
            self.stop_voice(Some("voice.off"));
            return true;
        }
        false
    }

    /// A key typed into the panel's input: words heard are kept there, not
    /// sent, and typing holds the microphone, until the input's sent or
    /// emptied.
    pub(super) fn voice_key_in_input(&mut self) {
        if let Some(v) = self.voice.as_mut().filter(|v| v.mode) {
            v.kept = true;
            v.heard = None;
        }
    }

    /// The model's question answered, or the voice model's: fetched
    /// (Enter, Fetch) or not (Not now, which ends voice mode).
    pub(super) fn voice_fetch(&mut self, yes: bool) {
        let voices = self.voice_needs_voices();
        // Not now for a profile's switch or learning outside Only my voice:
        // that alone is given up.
        if !yes && voices && !self.voice_weighs() {
            if let Some(v) = self.voice.as_mut() {
                (v.switching, v.learning, v.who) = (None, None, None);
            }
            self.show_toast(t("voice.switch.no_model"));
            self.request_redraw();
            return;
        }
        if !yes {
            self.stop_voice(Some(if voices { "voice.voices_declined" } else { "voice.off" }));
            return;
        }
        if let Some(v) = self.voice.as_mut().filter(|v| v.missing.is_some() && v.fetching.is_none()) {
            v.fetching = Some((0, v.missing.unwrap_or(0)));
            v.listener.say(listen::FETCH);
        } else if let Some(v) = self.voice.as_mut().filter(|v| voices && v.fetching.is_none()) {
            v.fetching = Some((0, listen::VOICE_MODEL_BYTES));
            (v.fetching_voices, v.voices_trouble) = (true, None);
            v.listener.say(listen::FETCH_VOICES);
        }
        self.request_redraw();
    }

    /// Whether the model's question, or the voice model's, waits for its
    /// answer.
    pub(super) fn voice_asks_fetch(&self) -> bool {
        let voices = self.voice_needs_voices();
        self.voice.as_ref().is_some_and(|v| v.fetching.is_none() && (v.missing.is_some() || voices))
    }

    // ---- whose voice ------------------------------------------------------

    /// Whether what voice mode hears is weighed by whose voice it's in:
    /// `voice.listen` "mine", Flow listening for the user's voice alone or
    /// learning it first.
    fn voice_weighs(&self) -> bool {
        self.config.voice.listen == "mine" && self.voice.as_ref().is_some_and(|v| v.mode)
    }

    /// Whether the listen asks for voiceprints: Only my voice, or a voice
    /// being learned or switched to in any mode.
    fn voice_asks_voices(&self) -> bool {
        self.voice_weighs() || self.voice.as_ref().is_some_and(|v| v.mode && (v.switching.is_some() || v.learning.is_some()))
    }

    /// Whether that needs the voice model, which flow-listen hasn't got.
    fn voice_needs_voices(&self) -> bool {
        self.voice_asks_voices() && self.voice.as_ref().is_some_and(|v| v.ready && !v.voices)
    }

    /// Whether `print`, a turn's voiceprint, is the voice profile in use's;
    /// any turn is outside Only my voice, or where the listen didn't ask
    /// for voiceprints, and none is where it did and none came, or no
    /// profile is in use.
    fn voice_is_mine(&self, print: Option<&[f32]>) -> bool {
        if !self.voice.as_ref().is_some_and(|v| v.asked_voices) || self.config.voice.listen != "mine" {
            return true;
        }
        let (Some(i), Some(print)) = (self.voice_profiles.in_use(), print) else { return false };
        let likeness = self.voice_profiles.profiles[i].likeness(print);
        let mine = likeness * 100.0 >= self.config.voice.match_at as f32;
        log::debug!("a voice {:.0}% like the profile in use's ({}% needed): {}", likeness * 100.0, self.config.voice.match_at, if mine { "theirs" } else { "not theirs" });
        mine
    }

    /// A turn's first voiceprint, while it goes on: a reading it began
    /// over, in "mine" mode, stops once it's the user's voice.
    fn voice_early(&mut self, print: &[f32]) {
        if !self.voice.as_ref().is_some_and(|v| v.mine_pending && v.speech) || !self.voice_is_mine(Some(print)) {
            return;
        }
        self.voice_stopped_by_mine();
    }

    /// The user's voice spoke over Flow's reading, in "mine" mode: it
    /// stops as it would have at once in "always", and where it can't,
    /// what was said goes nowhere.
    fn voice_stopped_by_mine(&mut self) {
        let Some(v) = self.voice.as_mut() else { return };
        v.mine_pending = false;
        let reading = v.speaking.is_some() || !v.to_say.is_empty();
        self.voice_spoken_over();
        if let Some(v) = self.voice.as_mut() {
            let stopped = v.cut.is_some() || v.asking.as_ref().is_some_and(|a| a.spoken_over.is_some());
            v.deaf = reading && !stopped;
        }
    }

    /// A sentence read aloud as Flow learns a voice: kept where it's long
    /// enough and like those before it; once there are enough, the voice is
    /// kept as a profile and the user told.
    fn voice_learned(&mut self, text: &str, seconds: f32, voice: Option<Vec<f32>>) {
        let Some(v) = self.voice.as_mut() else { return };
        let Some(learning) = v.learning.as_mut() else { return };
        // Nothing said in words, or no voiceprint (the voice model's
        // trouble, which the strip says).
        let Some(print) = voice.filter(|_| text.chars().any(char::is_alphanumeric)) else { return };
        match listen::learn(&learning.prints, &print, seconds) {
            listen::Learned::Short => learning.note = Some("voice.strip.learn_short"),
            listen::Learned::Unlike if learning.unlike > 0 => *learning = Learning { note: Some("voice.strip.learn_over"), ..Learning::new(learning.learn.clone()) },
            listen::Learned::Unlike => (learning.note, learning.unlike) = (Some("voice.strip.learn_unlike"), 1),
            listen::Learned::Kept => {
                learning.prints.push(print);
                (learning.note, learning.unlike) = (None, 0);
            }
        }
        log::debug!("learning a voice: {} of {} sentences", learning.prints.len(), listen::LEARN_SENTENCES);
        if learning.prints.len() < listen::LEARN_SENTENCES {
            return;
        }
        let Some(Learning { learn, prints, .. }) = v.learning.take() else { return };
        let (at, words) = match learn {
            Learn::First | Learn::New(_) => {
                let first = learn == Learn::First;
                let name = match learn {
                    Learn::New(name) => name,
                    _ => t("voice.profile.me").to_string(),
                };
                match self.voice_profiles.add(&name, prints.clone(), &self.config.voice) {
                    Ok(at) => (at, if first { t("voice.learned").to_string() } else { tf("voice.profile.learned", &[("name", &name)]) }),
                    Err(why) => {
                        self.show_toast(t(why.words()));
                        return;
                    }
                }
            }
            Learn::Again(at) => {
                self.voice_profiles.relearn(at, prints.clone());
                let name = self.voice_profiles.profiles.get(at).map(|p| p.name.clone()).unwrap_or_default();
                (at, tf("voice.profile.learned_again", &[("name", &name)]))
            }
        };
        self.keep_voice_profiles();
        // One too like another's: a switch may not tell them apart.
        match profiles::alike_profile(&self.voice_profiles.profiles, &prints, Some(at)) {
            Some(other) => {
                let (name, other) = (self.voice_profiles.profiles[at].name.clone(), self.voice_profiles.profiles[other].name.clone());
                self.show_toast(format!("{words} {}", tf("voice.profile.alike", &[("name", &name), ("other", &other)])));
            }
            None => self.show_toast(words),
        }
    }

    /// The voice profiles as they're kept, read afresh (the voice learned
    /// before profiles taken in as the first, and kept so), for voice mode
    /// and Settings. Snapshots read none.
    pub(super) fn read_voice_profiles(&mut self) {
        if self.snapshot.is_some() {
            return;
        }
        let (read, taken_in) = profiles::read_profiles(&profiles::profiles_path(), &listen::voiceprint_path(), t("voice.profile.me"), &self.config.voice);
        self.voice_profiles = read;
        if taken_in {
            log::info!("the voice learned before profiles is the first voice profile now");
            self.keep_voice_profiles();
        }
    }

    /// The voice profiles kept, saying so where they can't be.
    fn keep_voice_profiles(&mut self) {
        if self.snapshot.is_some() {
            return;
        }
        let path = profiles::profiles_path();
        if let Err(why) = profiles::keep_profiles(&path, &self.voice_profiles) {
            log::warn!("couldn't keep the voice profiles at {}: {why}", path.display());
            self.show_toast(tf("voice.profile.not_kept", &[("error", &why)]));
        }
    }

    /// The settings `[voice]` holds kept into the profile in use, as the
    /// config is saved.
    pub(super) fn keep_voice_profile(&mut self) {
        if self.voice_profiles.keep(&self.user.voice) {
            self.keep_voice_profiles();
        }
    }

    /// The voice profiles as Settings shows them.
    pub(super) fn voice_profile_rows(&self) -> Vec<settings::VoiceProfileRow> {
        let in_use = self.voice_profiles.in_use();
        self.voice_profiles
            .profiles
            .iter()
            .enumerate()
            .map(|(i, p)| settings::VoiceProfileRow { name: p.name.clone(), also: p.also.clone(), sentences: p.prints.len(), later: p.later.len(), in_use: in_use == Some(i) })
            .collect()
    }

    /// Profile `i` taken up: its settings on `[voice]`, saved, the
    /// assistant told at the next tending.
    fn wear_voice_profile(&mut self, i: usize) {
        self.voice_profiles.wear(i, &mut self.config.voice);
        self.keep_voice_profiles();
        self.save_config();
        log::info!("a voice profile taken up");
    }

    /// Settings' Add a voice…: its name asked for first.
    pub(super) fn ask_voice_profile_name(&mut self) {
        let taken = self.voice_profiles.profiles.iter().map(|p| p.name.clone()).collect();
        if let Some(m) = self.menu.as_mut() {
            m.naming = Some(settings::Naming::voice_profile(taken));
        }
    }

    /// A new voice profile named: its voice learned next, where the name's
    /// free.
    pub(super) fn add_voice_profile(&mut self, typed: &str) {
        let mut trial = self.voice_profiles.clone();
        if let Err(why) = trial.add(typed, vec![vec![0.0]], &self.config.voice) {
            self.show_toast(t(why.words()));
            return;
        }
        self.learn_voice(Learn::New(typed.to_string()));
    }

    /// Voice profile `i` named afresh.
    pub(super) fn rename_voice_profile(&mut self, i: usize, typed: &str) {
        match self.voice_profiles.rename(i, typed) {
            Ok(()) => {
                self.keep_voice_profiles();
                let name = self.voice_profiles.profiles[i].name.clone();
                self.show_toast(tf("voice.profile.renamed", &[("name", &name)]));
            }
            Err(why) => self.show_toast(t(why.words())),
        }
    }

    /// A voice profile's row's buttons: Use, Learn again, Rename…, Forget.
    /// True where Settings closed or a box opened over it.
    pub(super) fn voice_profile_setting(&mut self, i: usize, change: Change) -> bool {
        let rows = self.voice_profile_rows();
        let Some(row) = rows.get(i) else { return false };
        let acts = settings::profile_acts(row);
        let act = match change {
            Change::Action(a) => acts.get(a).copied(),
            Change::Toggle => acts.first().copied(),
            _ => None,
        };
        match act {
            Some(settings::ProfileAct::Use) => {
                self.wear_voice_profile(i);
                self.show_toast(tf("voice.profile.in_use", &[("name", &row.name)]));
                false
            }
            Some(settings::ProfileAct::Again) => {
                self.learn_voice(Learn::Again(i));
                true
            }
            Some(settings::ProfileAct::Rename) => {
                let now = std::iter::once(row.name.clone()).chain(row.also.iter().cloned()).collect::<Vec<_>>().join(", ");
                let taken = rows.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, r)| r.name.clone()).collect();
                if let Some(m) = self.menu.as_mut() {
                    m.naming = Some(settings::Naming::voice_profile_rename(i, now, taken));
                }
                true
            }
            Some(settings::ProfileAct::Forget) => {
                self.forget_voice_profile(i);
                false
            }
            None => false,
        }
    }

    /// Settings' Learn again, or a new profile named: Settings closes,
    /// voice mode comes on where it's off, and Flow learns the voice, a
    /// profile's old one kept until the new one is.
    fn learn_voice(&mut self, learn: Learn) {
        self.close_settings();
        if !self.voice_on() {
            self.toggle_voice();
        }
        if let Some(v) = self.voice.as_mut().filter(|v| v.mode) {
            (v.switching, v.who) = (None, None);
            v.learning = Some(Learning::new(learn));
        }
        // Heard again with voiceprints.
        self.voice_listen_changed();
        self.request_redraw();
    }

    /// Forget, pressed twice: voice profile `i` deleted, and the voice
    /// learned before profiles with it where it's that one.
    fn forget_voice_profile(&mut self, i: usize) {
        let Some(name) = self.voice_profiles.profiles.get(i).map(|p| p.name.clone()) else { return };
        if !self.voice_forget_at.is_some_and(|(at, when)| at == i && when.elapsed() < CONFIRM_WINDOW) {
            self.voice_forget_at = Some((i, Instant::now()));
            self.show_toast(tf("voice.profile.forget_again", &[("name", &name)]));
            return;
        }
        self.voice_forget_at = None;
        let Some(gone) = self.voice_profiles.forget(i) else { return };
        let old = listen::voiceprint_path();
        if listen::read_voiceprint(&old).is_some_and(|print| print.prints == gone.prints) {
            if let Err(why) = listen::forget_voiceprint(&old) {
                log::warn!("couldn't delete {}: {why}", old.display());
            }
        }
        if let Some(v) = self.voice.as_mut() {
            (v.switching, v.who) = (None, None);
            if matches!(v.learning.as_ref().map(|l| &l.learn), Some(Learn::Again(_))) {
                v.learning = None;
            }
        }
        self.keep_voice_profiles();
        self.show_toast(tf("voice.profile.forgotten", &[("name", &name)]));
    }

    // ---- switching voice profile ----------------------------------------

    /// Something for Flow to say, as a piece of its own.
    fn voice_say(&mut self, words: String) {
        if let Some(v) = self.voice.as_mut() {
            v.to_say.push_back(Piece { text: words, question: false });
        }
    }

    /// A switch's phrase asked for: heard only once it's been read in full,
    /// as a high-risk card's second question is, since the phrase said back
    /// over it would be taken for Flow's own voice.
    fn voice_ask_phrase(&mut self, words: String) {
        if let Some(v) = self.voice.as_mut() {
            v.to_say.push_back(Piece { text: words, question: true });
        }
    }

    /// Who spoke a message heard now, by the profile in use, for the
    /// assistant.
    fn voice_spoken_by(&self) -> Option<SpokenBy> {
        let name = self.voice_profiles.in_use_name()?;
        Some(SpokenBy { name: name.to_string(), matched: self.config.voice.listen == "mine" })
    }

    /// A turn that asks to switch voice profile ("this is Aki"), caught as
    /// `ends_voice` is, whatever the voice: the switch begins, where a card
    /// doesn't wait. True where it was one.
    fn voice_switch_asked(&mut self, text: &str, purpose: Purpose) -> bool {
        if self.voice_profiles.profiles.is_empty() {
            return false;
        }
        let Some(v) = self.voice.as_ref().filter(|v| v.mode && v.learning.is_none()) else { return false };
        // By name, after Flow's name, or within `CALLED_FOR` of it alone.
        let said = match (self.config.voice.listen == "name", listen::called(text)) {
            (false, _) => text,
            (true, Some(rest)) if !rest.is_empty() => rest,
            (true, None) if v.called_at.is_some_and(|at| at.elapsed() < CALLED_FOR) => text,
            _ => return false,
        };
        // Flow's own voice back from the speakers taken off it.
        let Some(said) = self.voice_past_echo(said) else { return false };
        let Some(asked) = profiles::switch_asked(&said, &self.voice_profiles) else { return false };
        log::info!("asked by voice to switch voice profile");
        if let Some(v) = self.voice.as_mut() {
            // A reply spoken over for it stays stopped.
            (v.over, v.cut, v.called_at) = (None, None, None);
        }
        self.stop_reading();
        if purpose == Purpose::Answer || self.ai.awaiting.is_some() {
            self.voice_say(t("voice.switch.card_first").to_string());
            return true;
        }
        let to = match asked {
            SwitchAsk::To(i) => Some(i),
            SwitchAsk::Anyone => None,
        };
        if let Some(i) = to.filter(|i| Some(*i) == self.voice_profiles.in_use()) {
            let name = self.voice_profiles.profiles[i].name.clone();
            self.voice_say(tf("voice.switch.already", &[("name", &name)]));
            return true;
        }
        self.start_switch(to, false, None);
        true
    }

    /// A switch begun: Flow asks for a phrase said back, picked at random,
    /// and the next turn is weighed against every profile.
    fn start_switch(&mut self, to: Option<usize>, reconfirm: bool, waiting: Option<Unclaimed>) {
        let phrase = t(&format!("voice.switch.phrase.{}", profiles::pick_phrase())).to_string();
        let words = match to.and_then(|i| self.voice_profiles.profiles.get(i)) {
            Some(p) => tf("voice.switch.say", &[("name", &p.name), ("phrase", &phrase)]),
            None => tf("voice.switch.say_anyone", &[("phrase", &phrase)]),
        };
        let Some(v) = self.voice.as_mut() else { return };
        v.who = None;
        v.switching = Some(Switching { to, reconfirm, phrase, tries: 0, since: Instant::now(), waiting });
        self.voice_ask_phrase(words);
        // Heard again with voiceprints.
        self.voice_listen_changed();
        self.request_redraw();
    }

    /// A turn heard while a switch or "who is speaking?" waits: for that
    /// alone, whatever the voice, Flow's own voice taken off first.
    fn voice_profile_turn(&mut self, text: &str, print: Option<Vec<f32>>) {
        let Some(text) = self.voice_understood(text) else { return };
        if listen::ends_voice(&text) {
            if let Some(v) = self.voice.as_mut() {
                (v.switching, v.who) = (None, None);
            }
            self.end_voice_by_voice();
            return;
        }
        // The profile in use's own voice (any, outside Only my voice) saying
        // something else is heard as any turn is, so nothing it says is lost.
        let mine = self.voice_is_mine(print.as_deref());
        let switching = self.voice.as_ref().and_then(|v| v.switching.as_ref()).map(|sw| profiles::said_phrase(&text, &sw.phrase));
        match switching {
            Some(true) => self.voice_switch_heard(print),
            Some(false) if mine => self.voice_heard(&text),
            Some(false) => log::debug!("heard something other than the phrase; passed over"),
            None if mine && profiles::who_answer(&text, &self.voice_profiles, self.voice_profiles.in_use()) == Who::Unclear => {
                if let Some(v) = self.voice.as_mut() {
                    v.who = None;
                }
                self.voice_heard(&text);
            }
            None => self.voice_who_heard(&text, print),
        }
    }

    /// The phrase said back: its voice weighed against every profile.
    fn voice_switch_heard(&mut self, print: Option<Vec<f32>>) {
        let Some(sw) = self.voice.as_ref().and_then(|v| v.switching.as_ref()) else { return };
        // No voiceprint: the voice model's trouble, which the strip says.
        let Some(print) = print else { return };
        let bar = if sw.reconfirm { self.config.voice.match_at as f32 / 100.0 } else { profiles::SWITCH_AT };
        let (named, reconfirm) = (sw.to, sw.reconfirm);
        let result = profiles::switch_to(&self.voice_profiles.profiles, &print, named, bar);
        log::debug!("the phrase's voice: {result:?}");
        let names: Vec<String> = self.voice_profiles.profiles.iter().map(|p| p.name.clone()).collect();
        let name = |i: Option<usize>| i.and_then(|i| names.get(i)).cloned().unwrap_or_default();
        match result {
            Ok(i) => self.voice_switched(i, print),
            Err(profiles::NoMatch::CantTell { likest, next }) => {
                let words = tf("voice.switch.cant_tell", &[("name", &name(Some(likest))), ("other", &name(Some(next)))]);
                if let Some(v) = self.voice.as_mut() {
                    v.switching = None;
                }
                self.voice_say(words);
            }
            Err(profiles::NoMatch::Unlike) => {
                let Some(sw) = self.voice.as_mut().and_then(|v| v.switching.as_mut()) else { return };
                sw.tries += 1;
                if sw.tries < 2 {
                    sw.since = Instant::now();
                    let words = tf("voice.switch.again", &[("phrase", &sw.phrase)]);
                    self.voice_ask_phrase(words);
                    return;
                }
                let words = match (reconfirm, named) {
                    (true, Some(_)) => tf("voice.who.still_unlike", &[("name", &name(named))]),
                    (_, Some(_)) => tf("voice.switch.unlike", &[("name", &name(named))]),
                    _ => t("voice.switch.no_one").to_string(),
                };
                if let Some(v) = self.voice.as_mut() {
                    v.switching = None;
                }
                self.voice_say(words);
            }
        }
        self.request_redraw();
    }

    /// The phrase said in profile `i`'s voice: taken up, or the profile in
    /// use reconfirmed and adjusted; the words that waited go in as theirs.
    fn voice_switched(&mut self, i: usize, print: Vec<f32>) {
        let Some(sw) = self.voice.as_mut().and_then(|v| v.switching.take()) else { return };
        let name = self.voice_profiles.profiles[i].name.clone();
        let words = if sw.reconfirm && self.voice_profiles.in_use() == Some(i) {
            // Surely theirs: the turn that missed and the phrase adjust it.
            let mut prints = sw.waiting.as_ref().map(|w| w.prints.clone()).unwrap_or_default();
            prints.push(print);
            self.voice_profiles.profiles[i].adjust(prints);
            self.keep_voice_profiles();
            log::info!("the voice profile in use reconfirmed and adjusted");
            tf("voice.switch.reconfirmed", &[("name", &name)])
        } else if self.voice_profiles.in_use() == Some(i) {
            tf("voice.switch.already", &[("name", &name)])
        } else {
            // Taken up first, so it's said in their voice.
            self.wear_voice_profile(i);
            tf("voice.switch.hello", &[("name", &name)])
        };
        self.voice_say(words);
        if let Some(waiting) = sw.waiting {
            self.voice_put_heard(&waiting.text);
        }
    }

    /// A turn in another voice than the profile in use's, in Only my
    /// voice: Flow asks who's speaking, its words waiting for the answer.
    /// False where it doesn't ask (Ask who's speaking off, no profiles, a
    /// card waiting, asked too lately), and the turn's left as before.
    fn voice_ask_who(&mut self, text: &str, print: Option<&[f32]>) -> bool {
        if !self.config.voice.ask_who || self.voice_profiles.profiles.is_empty() || self.ai.awaiting.is_some() || !text.chars().any(char::is_alphanumeric) {
            return false;
        }
        let Some(print) = print else { return false };
        // Flow's own voice back from the speakers isn't anyone to ask
        // about: where no one cancels it (Windows, or the Mac with
        // flow-listen not playing), a reading's last words come back as
        // a voice that isn't the profile's.
        let Some(text) = self.voice_past_echo(text) else { return false };
        let in_use = self.voice_profiles.in_use();
        let like = profiles::sounds_like(&self.voice_profiles.profiles, print, in_use);
        let Some(v) = self.voice.as_ref().filter(|v| v.switching.is_none() && v.who.is_none() && v.learning.is_none()) else { return false };
        if !v.who_asks.may_ask(like.is_some(), Instant::now()) {
            return false;
        }
        let name = |i: usize| self.voice_profiles.profiles[i].name.clone();
        let words = match (like, in_use) {
            (Some(i), _) => tf("voice.who.like", &[("name", &name(i))]),
            (None, Some(u)) => tf("voice.who.not", &[("name", &name(u))]),
            (None, None) => t("voice.who.who").to_string(),
        };
        log::info!("asking who's speaking{}", if like.is_some() { ", a voice known" } else { "" });
        let Some(v) = self.voice.as_mut() else { return false };
        v.who = Some(WhoAsk { unclaimed: Unclaimed { text, prints: vec![print.to_vec()] }, like, since: Instant::now(), again: false });
        self.voice_say(words);
        true
    }

    /// The answer to "who is speaking?".
    fn voice_who_heard(&mut self, text: &str, print: Option<Vec<f32>>) {
        let in_use = self.voice_profiles.in_use();
        let answer = profiles::who_answer(text, &self.voice_profiles, in_use);
        log::debug!("who's speaking answered: {answer:?}");
        let Some(like) = self.voice.as_ref().and_then(|v| v.who.as_ref()).map(|w| w.like) else { return };
        let names: Vec<String> = self.voice_profiles.profiles.iter().map(|p| p.name.clone()).collect();
        let name = |i: usize| names.get(i).cloned().unwrap_or_default();
        match answer {
            // "Is this Aki speaking?" Yes, in Aki's voice: taken up at once;
            // in another voice, the phrase.
            Who::Yes if like.is_some() => {
                let i = like.unwrap_or_default();
                let theirs = print.as_deref().is_some_and(|p| self.voice_profiles.profiles[i].likeness(p) * 100.0 >= self.config.voice.match_at as f32);
                let Some(who) = self.voice.as_mut().and_then(|v| v.who.take()) else { return };
                if theirs {
                    let words = tf("voice.switch.hello", &[("name", &name(i))]);
                    self.wear_voice_profile(i);
                    self.voice_say(words);
                    self.voice_put_heard(&who.unclaimed.text);
                } else {
                    self.start_switch(Some(i), false, Some(who.unclaimed));
                }
            }
            Who::No if like.is_some() => {
                if let Some(who) = self.voice.as_mut().and_then(|v| v.who.as_mut()) {
                    (who.like, who.again, who.since) = (None, true, Instant::now());
                }
                self.voice_say(t("voice.who.who").to_string());
            }
            Who::Me | Who::Named(_) => {
                let Some(who) = self.voice.as_mut().and_then(|v| v.who.take()) else { return };
                match (answer, in_use) {
                    (Who::Named(i), _) => self.start_switch(Some(i), false, Some(who.unclaimed)),
                    (_, Some(u)) => self.start_switch(Some(u), true, Some(who.unclaimed)),
                    _ => self.start_switch(None, false, Some(who.unclaimed)),
                }
            }
            Who::Unknown(name) => {
                if let Some(v) = self.voice.as_mut() {
                    v.who = None;
                }
                self.voice_say(tf("voice.who.unknown", &[("name", &name)]));
            }
            Who::Nobody => {
                log::info!("told it's nobody: other voices left unasked until voice mode next comes on");
                if let Some(v) = self.voice.as_mut() {
                    v.who = None;
                    v.who_asks.nobody();
                }
            }
            // Anything else: asked once more, then taken as no answer.
            _ => {
                let again = self.voice.as_ref().and_then(|v| v.who.as_ref()).is_some_and(|w| w.again);
                if again {
                    self.voice_who_unanswered();
                } else {
                    if let Some(who) = self.voice.as_mut().and_then(|v| v.who.as_mut()) {
                        (who.again, who.since) = (true, Instant::now());
                    }
                    self.voice_say(t("voice.who.again").to_string());
                }
            }
        }
        self.request_redraw();
    }

    /// Nobody answered who's speaking: the words dropped, and no voice
    /// asked about for `ASK_AGAIN_AFTER`.
    fn voice_who_unanswered(&mut self) {
        if let Some(v) = self.voice.as_mut() {
            v.who = None;
            v.who_asks.unanswered(Instant::now());
        }
        log::debug!("nobody answered who's speaking");
    }

    /// `voice.listen` changed: the listen going on, if nobody's speaking,
    /// is asked afresh, with voiceprints or without.
    pub(super) fn voice_listen_changed(&mut self) {
        if let Some(v) = self.voice.as_mut().filter(|v| v.asked.is_some() && !v.speech && !v.hearing && !v.holding) {
            v.listener.say(listen::HOLD);
            (v.asked, v.holding) = (None, true);
        }
    }

    // ---- dictation --------------------------------------------------------

    /// Dictation, asked for: `/dictate` and the palette (`held` none, one
    /// turn), or its key pressed (held until it's let go).
    pub(super) fn dictate(&mut self, held: Option<PhysicalKey>) {
        if let Some(v) = &self.voice {
            if matches!(v.dictate, Dictation::Held(_)) && held.is_some() {
                return;
            }
        }
        let working = self.ai.busy || self.tools.is_some() || self.ai.awaiting.is_some();
        let speaking = self.voice.as_ref().is_some_and(|v| v.speaking.is_some() || !v.to_say.is_empty());
        if working || speaking {
            self.show_toast(t("voice.dictate_busy"));
            return;
        }
        if !self.start_listener() {
            return;
        }
        if !self.ai.open {
            self.ai.open = true;
            self.relayout();
        }
        self.ai.focus = true;
        if let Some(v) = self.voice.as_mut() {
            v.dictate = held.map_or(Dictation::Once, Dictation::Held);
            v.used = Instant::now();
            // Words heard and waiting to go stay as they are, unsent.
            v.heard = None;
        }
        self.request_redraw();
    }

    /// A key let go: dictation's ends, a turn already begun heard to its
    /// end first.
    /// Hold to Talk's key pressed: voice mode comes on where it's off, a
    /// reply being read stops (so on speakers Flow never hears itself over
    /// what's said), and in "key" mode the microphone listens until it's
    /// let go.
    pub(super) fn hold_to_talk(&mut self, key: PhysicalKey) {
        if !self.voice_on() {
            self.start_voice();
        }
        let Some(v) = self.voice.as_mut() else { return };
        v.to_say.retain(|p| p.question);
        if v.speaking.as_ref().is_some_and(|(_, p, _)| !p.question) {
            v.speaking = None;
        }
        v.cut = None;
        v.talk = Talk::Held(key);
        self.request_redraw();
    }

    pub(super) fn key_released(&mut self, key: PhysicalKey) {
        if let Some(v) = self.voice.as_mut().filter(|v| v.talk == Talk::Held(key)) {
            v.talk = Talk::Ending(Instant::now());
            self.request_redraw();
        }
        let Some(v) = self.voice.as_mut() else { return };
        if v.dictate == Dictation::Held(key) {
            v.dictate = if v.speech || v.hearing { Dictation::Ending(Instant::now()) } else { Dictation::Off };
            v.used = Instant::now();
            self.request_redraw();
        }
    }

    /// Words dictated, put at the input's caret.
    fn dictated(&mut self, text: &str) {
        let at = self.ai.input.caret();
        let before = at.checked_sub(1).and_then(|i| self.ai.input.chars().get(i).copied());
        let spaced = match before {
            Some(c) if !c.is_whitespace() && !listen::mostly_japanese(text) => format!(" {text}"),
            _ => text.to_string(),
        };
        self.ai.input.type_text(&spaced);
        if let Some(v) = self.voice.as_mut() {
            if matches!(v.dictate, Dictation::Once | Dictation::Ending(_)) {
                v.dictate = Dictation::Off;
            }
            v.used = Instant::now();
            v.spoken.get_or_insert(listen::Said::Dictated);
        }
    }

    // ---- what flow-listen says ------------------------------------------

    /// A line flow-listen said.
    pub(super) fn on_voice(&mut self, from: u64, told: Told) {
        let Some(v) = self.voice.as_mut().filter(|v| v.number == from) else { return };
        let nothing = listen::came_to_nothing(v.hearing, &told);
        v.deaf = listen::still_deaf(v.deaf, v.hearing, &told);
        match told {
            Told::Ready { plays, voices } => {
                v.ready = true;
                v.plays = plays;
                v.voices = voices;
                v.missing = None;
                v.fetching = None;
            }
            Told::Voices => {
                (v.voices, v.fetching, v.fetching_voices, v.voices_trouble) = (true, None, false, None);
            }
            Told::Voice(print) => self.voice_early(&print),
            // Flow's speech played through flow-listen, ended; stopped by
            // Flow itself, nothing more to do.
            Told::Played { id, stopped, error } => {
                if !stopped {
                    self.voice_said(id, error.map_or(Ok(()), Err));
                }
            }
            Told::Missing { bytes } => {
                v.missing = Some(bytes);
                if !self.ai.open {
                    self.ai.open = true;
                    self.relayout();
                }
            }
            Told::Fetching { done, of } => v.fetching = Some((done, of)),
            Told::Open => {
                v.open = true;
                v.mic_since = Instant::now();
            }
            Told::Closed => {
                v.open = false;
                v.mic_since = Instant::now();
                v.speech = false;
                v.level = 0.0;
                v.holding = false;
                // Held, not a turn's end: no words are to come.
                if !v.hearing {
                    v.over = None;
                }
            }
            Told::Level(level) => {
                v.level = level;
                // The turn that ended came to nothing (a cough): what waited
                // for its words goes on, and a reading it stopped reads on.
                if nothing {
                    log::debug!("a turn came to nothing");
                    (v.hearing, v.over_pending, v.mine_pending, v.over) = (false, false, false, None);
                    v.quiet_since = Instant::now();
                    let cut = v.cut.take();
                    if let Some(cut) = cut {
                        self.read_on(cut);
                    }
                }
            }
            Told::Speech(on) => {
                v.speech = on;
                v.hearing = !on;
                v.quiet_since = Instant::now();
                if on {
                    (v.sounded, v.silences) = (true, 0);
                }
                v.over_since = None;
                log::debug!("speech {}{}", if on { "began" } else { "ended" }, if v.speaking.is_some() { ", as Flow reads" } else { "" });
                if on && matches!(v.asked, Some(Purpose::Turn | Purpose::Answer)) && v.asked_voices && v.learning.is_none() {
                    // Only the user's voice: a reading stops once the voice
                    // is theirs, so a TV doesn't stop it.
                    v.mine_pending = v.speaking.is_some() || !v.to_say.is_empty();
                } else if on && matches!(v.asked, Some(Purpose::Turn | Purpose::Answer)) && self.config.voice.listen == "name" {
                    // By name: what's said is weighed once it's heard, so a
                    // TV doesn't stop the reading, nor Flow's own voice.
                    let question = v.speaking.as_ref().map(|(_, p, _)| p).or(v.to_say.front()).is_some_and(|p| p.question);
                    let reading = v.speaking.is_some() || !v.to_say.is_empty();
                    v.over_pending = reading && !question;
                    v.deaf = reading && question;
                } else if on && matches!(v.asked, Some(Purpose::Turn | Purpose::Answer)) {
                    // A sound isn't words yet: what's being read goes on,
                    // and stops once what's said is understood
                    // (`voice_understood`, `voice_answered`). Where it can't
                    // be stopped so, what's said goes nowhere.
                    let reading = v.speaking.is_some() || !v.to_say.is_empty();
                    let over = self.voice_began_over();
                    if let Some(v) = self.voice.as_mut() {
                        v.deaf = reading && over.is_none();
                        v.over = over;
                    }
                }
            }
            Told::Heard { text, language, seconds, voice } => {
                if !text.is_empty() {
                    (v.sounded, v.silences) = (true, 0);
                }
                // Learning a voice: the sentence is for that alone.
                if v.learning.is_some() && v.asked == Some(Purpose::Turn) && !v.deaf {
                    (v.asked, v.hearing, v.over_pending, v.mine_pending, v.over) = (None, false, false, false, None);
                    v.quiet_since = Instant::now();
                    self.voice_learned(&text, seconds, voice);
                    if let Some(cut) = self.voice.as_mut().and_then(|v| v.cut.take()) {
                        self.read_on(cut);
                    }
                    self.request_redraw();
                    return;
                }
                // A phrase said back for a switch, or the answer to who's
                // speaking: for that alone, whatever the voice.
                let blocked = self.voice_now(false).is_some_and(|(_, blocked)| blocked);
                let Some(v) = self.voice.as_mut() else { return };
                if (v.switching.is_some() || v.who.is_some()) && v.asked == Some(Purpose::Turn) && !v.deaf && !blocked {
                    (v.asked, v.hearing, v.over_pending, v.mine_pending) = (None, false, false, false);
                    v.quiet_since = Instant::now();
                    self.voice_profile_turn(&text, voice);
                    if let Some(v) = self.voice.as_mut() {
                        v.over = None;
                    }
                    if let Some(cut) = self.voice.as_mut().and_then(|v| v.cut.take()) {
                        self.read_on(cut);
                    }
                    self.request_redraw();
                    return;
                }
                // Only the user's voice: whose it is, before anything's done
                // with it. Spoken over a reading too briefly for a first
                // voiceprint, it stops the reading now.
                let mine = self.voice_is_mine(voice.as_deref());
                if mine && self.voice.as_ref().is_some_and(|v| v.mine_pending) {
                    self.voice_stopped_by_mine();
                }
                let Some(v) = self.voice.as_mut() else { return };
                v.mine_pending = false;
                let purpose = v.asked.take();
                let deaf = std::mem::take(&mut v.deaf);
                let over = std::mem::take(&mut v.over_pending);
                if let Talk::Ending(_) = v.talk {
                    v.talk = Talk::Up;
                }
                v.hearing = false;
                v.quiet_since = Instant::now();
                log::debug!("heard {} characters in {language} for {purpose:?}", text.chars().count());
                // Heard while something voice mustn't answer is in front.
                let blocked = self.voice_now(false).is_some_and(|(_, blocked)| blocked);
                match purpose {
                    // Held meanwhile: dropped.
                    None => {}
                    _ if text.is_empty() => {}
                    // Asked to switch voice profile, whatever the voice.
                    Some(p @ (Purpose::Turn | Purpose::Answer)) if !deaf && !blocked && self.voice_switch_asked(&text, p) => {}
                    // Another voice than the profile in use's: who's speaking?
                    Some(Purpose::Turn) if !mine && !deaf && !blocked && self.voice_ask_who(&text, voice.as_deref()) => {}
                    Some(_) if !mine => {
                        log::debug!("heard a voice that isn't the profile in use's; dropped");
                        if let Some(v) = self.voice.as_mut() {
                            v.not_mine_at = Some(Instant::now());
                        }
                    }
                    Some(Purpose::Turn | Purpose::Answer) if deaf || blocked => log::debug!("heard while {}; dropped", if deaf { "Flow read" } else { "something else was in front" }),
                    Some(p @ (Purpose::Turn | Purpose::Answer)) if self.config.voice.listen == "name" => {
                        if let Some(said) = self.voice_called(&text, over) {
                            match p {
                                Purpose::Answer => self.voice_answered(&said),
                                _ => self.voice_heard(&said),
                            }
                        }
                    }
                    Some(Purpose::Answer) => self.voice_answered(&text),
                    Some(Purpose::Dictate) => self.dictated(&text),
                    Some(Purpose::Turn) => self.voice_heard(&text),
                }
                if let Some(v) = self.voice.as_mut() {
                    v.over = None;
                }
                // A reading stopped for nothing heard reads on.
                if let Some(cut) = self.voice.as_mut().and_then(|v| v.cut.take()) {
                    self.read_on(cut);
                }
            }
            // The voice model wouldn't fetch or load: voice mode goes on,
            // the strip saying so, and what's heard in "mine" mode, with no
            // voiceprint, isn't taken for the user's.
            Told::Error { kind, detail } if kind == "voices" || kind == "voices-fetch" => {
                log::warn!("flow-listen: {kind}: {detail}");
                if kind == "voices-fetch" {
                    (v.fetching, v.fetching_voices) = (None, false);
                }
                v.voices_trouble = Some(if kind == "voices-fetch" { "voice.strip.fetch_voices_again" } else { "voice.strip.voices_failed" });
            }
            Told::Error { kind, detail } => {
                log::warn!("flow-listen: {kind}: {detail}");
                v.asked = None;
                (v.hearing, v.deaf) = (false, false);
                v.holding = false;
                // A microphone that's worked going silent is a hiccup, not
                // a refusal: listened through again shortly.
                if kind == "microphone-silent" && v.sounded && v.silences < SILENCES {
                    v.silences += 1;
                    v.listen_after = Some(Instant::now() + SILENCE_PAUSE);
                    log::info!("the microphone went silent after working; listening again ({} of {SILENCES})", v.silences);
                } else if let Some(words) = listen::error_words(&kind) {
                    self.stop_voice(Some(words));
                }
            }
            Told::Ended => self.stop_voice(Some("voice.error.ended")),
        }
        self.request_redraw();
    }

    /// A turn heard in "name" mode: what it says after Flow's name, or the
    /// whole of it within `CALLED_FOR` of the name said alone; none where
    /// it wasn't for Flow, or was the name alone. Called while Flow read a
    /// reply (`over`), the reading stops, as it would have at once.
    fn voice_called(&mut self, text: &str, over: bool) -> Option<String> {
        let v = self.voice.as_mut()?;
        let said = match listen::called(text) {
            Some("") => {
                v.called_at = Some(Instant::now());
                log::debug!("called by name");
                None
            }
            Some(rest) => Some(rest.to_string()),
            None if v.called_at.is_some_and(|at| at.elapsed() < CALLED_FOR) => Some(text.to_string()),
            None => {
                log::debug!("heard a turn not for Flow; dropped");
                return None;
            }
        };
        if said.is_some() {
            v.called_at = None;
        }
        if over || said.is_none() && v.called_at.is_some() {
            v.to_say.retain(|p| p.question);
            if v.speaking.as_ref().is_some_and(|(_, p, _)| !p.question) {
                v.speaking = None;
            }
        }
        said
    }

    /// A turn's words, heard: into the input, after what's there, sent
    /// once the user's paused `voice.send_after`.
    fn voice_heard(&mut self, text: &str) {
        let Some(text) = self.voice_understood(text) else { return };
        if listen::ends_voice(&text) {
            self.end_voice_by_voice();
            return;
        }
        self.voice_put_heard(&text);
    }

    /// Words heard, into the input after what's there, marked as spoken
    /// under the profile in use.
    fn voice_put_heard(&mut self, text: &str) {
        let by = self.voice_spoken_by();
        let typed = self.ai.input.text();
        let joined = if typed.trim().is_empty() { text.to_string() } else { format!("{} {text}", typed.trim_end()) };
        self.ai.input.set(&joined);
        self.ai.focus = true;
        if let Some(v) = self.voice.as_mut() {
            v.heard = Some(Instant::now());
            v.spoken = Some(listen::Said::Heard);
            v.spoken_by = by;
        }
    }

    /// What Flow can have read aloud as the turn just heard was spoken: over
    /// a reading that went on, or stopped for it, or just after one ended,
    /// whose last words may still have been coming back from the speakers.
    fn own_words(&self) -> Option<String> {
        let v = self.voice.as_ref()?;
        if let Some(cut) = &v.cut {
            return Some(cut.said.clone());
        }
        if let Some(over) = &v.over {
            return Some(over.read.said(v.speaking.as_ref().map(|(_, piece, _)| (piece.text.as_str(), v.began.elapsed()))));
        }
        let (said, ..) = v.last_read.as_ref().filter(|(_, at, _)| at.elapsed() < ECHO_AFTER)?;
        Some(listen::just_read(Some(said), "", Duration::ZERO))
    }

    /// Whether Flow has heard itself through the output it reads on.
    fn echoing(&self) -> bool {
        self.voice.as_ref().is_some_and(|v| self.echoes_on(&v.output, 1))
    }

    /// What's heard past Flow's own voice back from the speakers, as
    /// `voice_understood` reads it, but changing nothing: None where it was
    /// all Flow's own, or nothing a word's made of is left.
    fn voice_past_echo(&self, text: &str) -> Option<String> {
        let left = match self.own_words() {
            Some(said) => listen::past_echo(text, &said, self.echoing()).to_string(),
            None => text.to_string(),
        };
        left.chars().any(char::is_alphanumeric).then_some(left)
    }

    /// A turn heard, understood (`voice::meant`): the words said to Flow,
    /// its own voice taken off, a reading they were said over stopped for
    /// them. None where there's nothing to do with it: only stopping the
    /// reading, or a noise, a murmur or Flow's own voice, which leave it
    /// going on.
    fn voice_understood(&mut self, text: &str) -> Option<String> {
        let (said, echoing) = (self.own_words(), self.echoing());
        let v = self.voice.as_mut()?;
        let cut = v.cut.take();
        let over = v.over.take().is_some() || cut.is_some();
        match listen::meant(text, said.as_deref(), over, echoing) {
            Meant::Turn(text) => {
                if over {
                    self.stop_reading();
                }
                Some(text)
            }
            Meant::Stop => {
                self.stop_reading();
                None
            }
            Meant::Nothing => {
                if let Some(cut) = cut {
                    self.read_on(cut);
                }
                None
            }
            Meant::Echo => {
                let output = match (cut, over) {
                    (Some(cut), _) => {
                        let output = cut.output.clone();
                        self.read_on(cut);
                        output
                    }
                    (None, true) => v.output.clone(),
                    (None, false) => v.last_read.take().and_then(|(_, _, output)| output),
                };
                self.heard_itself(output, false, listen::surely_echo(text));
                None
            }
        }
    }

    /// A reply's reading stopped, what's read and what waits; a card's
    /// question is still asked.
    fn stop_reading(&mut self) {
        let Some(v) = self.voice.as_mut() else { return };
        v.to_say.retain(|p| p.question);
        if v.speaking.as_ref().is_some_and(|(_, p, _)| !p.question) {
            log::debug!("a reply's reading stopped by what was said over it");
            v.speaking = None;
        }
    }

    /// Asked by voice to stop listening (`voice::ends_voice`): what's read
    /// stops, a card waiting is left to the keys, nothing more is heard, and
    /// Flow says "Voice mode off." before it ends (`tend_voice`).
    fn end_voice_by_voice(&mut self) {
        let Some(v) = self.voice.as_mut().filter(|v| v.mode) else { return };
        log::info!("voice mode ending, asked by voice");
        v.to_say.clear();
        v.speaking = None;
        (v.over, v.cut) = (None, None);
        v.heard = None;
        if let Some(ask) = v.asking.as_mut() {
            ask.left = true;
        }
        v.ending = Ending::Saying;
        v.to_say.push_back(Piece { text: t("voice.said_off").to_string(), question: false });
        self.request_redraw();
    }

    /// The assistant's `end_voice_mode`: voice mode ends once its reply has
    /// been read, saying so. False where voice mode isn't on.
    pub(super) fn end_voice_after_reply(&mut self) -> bool {
        let Some(v) = self.voice.as_mut().filter(|v| v.mode) else { return false };
        log::info!("voice mode ending after this reply, as the assistant was asked");
        if v.ending == Ending::No {
            v.ending = Ending::AfterReply;
        }
        true
    }

    /// How the words being sent came, and under whose voice profile, taken
    /// as they go: the line the assistant is told with them (`Said::told`).
    pub(super) fn take_spoken(&mut self) -> Option<(listen::Said, Option<SpokenBy>)> {
        let v = self.voice.as_mut()?;
        let by = v.spoken_by.take();
        v.spoken.take().map(|said| (said, by))
    }

    // ---- reading aloud ----------------------------------------------------

    /// The reply's text since the last piece read, read aloud as a piece:
    /// as a tool call comes, and as the turn ends.
    pub(super) fn voice_read_reply(&mut self) {
        let read_aloud = self.config.voice.read_aloud;
        let len = self.ai.entries.len();
        let Some(v) = self.voice.as_mut().filter(|v| v.mode) else { return };
        let from = v.read_to.min(len);
        v.read_to = len;
        if !read_aloud {
            return;
        }
        let text: Vec<String> = self.ai.entries[from..]
            .iter()
            .filter_map(|e| match e {
                Entry::Assistant(text) => Some(listen::speakable(text)),
                _ => None,
            })
            .filter(|s| !s.is_empty())
            .collect();
        if !text.is_empty() {
            v.to_say.push_back(Piece { text: text.join(" "), question: false });
        }
    }

    /// flow-say ended piece `n`.
    pub(super) fn voice_said(&mut self, n: u64, result: Result<(), String>) {
        let Some(v) = self.voice.as_mut() else { return };
        if v.speaking.as_ref().is_none_or(|(at, ..)| *at != n) {
            return;
        }
        let Some((_, piece, speaker)) = v.speaking.take() else { return };
        speaker.ended();
        log::debug!("done reading");
        // Nobody's quiet while Flow speaks: the idle stop counts from here.
        v.quiet_since = Instant::now();
        if let Some(over) = v.over.as_mut() {
            over.read.ended(&piece.text);
        }
        if !piece.question {
            v.last_read = Some((piece.text.clone(), Instant::now(), v.output.clone()));
        }
        let failed = result.is_err();
        if let Err(why) = &result {
            log::warn!("flow-say didn't read a piece: {why}");
        }
        if piece.question {
            if let Some(ask) = v.asking.as_mut() {
                match failed {
                    false => ask.read = Some(Instant::now()),
                    // Never read in full: no answer heard counts for it.
                    true => ask.left = true,
                }
            }
        }
        if failed && !std::mem::replace(&mut v.say_told, true) {
            self.show_toast(t("voice.say_failed"));
        }
        self.request_redraw();
    }

    /// The next piece, read where nothing is.
    fn speak_next(&mut self) {
        // The microphone as it'll be while the next piece is read, so it's
        // never opened or closed in the middle of the reading.
        let open_while = self.voice_now(true).is_some_and(|(now, _)| listen::wants(now).is_some());
        let Some(v) = self.voice.as_mut() else { return };
        if v.speaking.is_some() || v.to_say.is_empty() {
            v.mic_wait = None;
            return;
        }
        if v.waits_for_turn() {
            return;
        }
        let settled = v.open == open_while && !v.holding && v.mic_since.elapsed() >= MIC_SETTLE;
        let since = *v.mic_wait.get_or_insert_with(Instant::now);
        if !settled && since.elapsed() < MIC_WAIT {
            return;
        }
        v.mic_wait = None;
        let Some(piece) = v.to_say.pop_front() else { return };
        v.output = crate::sound::output_name();
        let Some(program) = listen::installed(listen::SAY, &crate::apps::dir()) else {
            // Nothing reads: replies stay on screen, and cards go to the keys.
            v.to_say.clear();
            if let Some(ask) = v.asking.as_mut() {
                ask.left = true;
            }
            return;
        };
        let n = next_number();
        let voice = listen::reading_voice(&self.config.voice, &piece.text);
        let waker = self.waker.clone();
        // Through flow-listen where it plays (the Mac's voice processing),
        // which takes Flow's voice out of what it hears; else by flow-say.
        let spoken = match v.plays {
            true => {
                let wav = std::env::temp_dir().join(format!("flow-say-{}-{n}.wav", std::process::id()));
                listen::speak_through(&program, voice.as_deref(), &piece.text, wav, n, v.listener.lines(), move |why| waker.send(UserEvent::VoiceSaid(n, Err(why))))
            }
            false => listen::speak(&program, voice.as_deref(), &piece.text, move |result| waker.send(UserEvent::VoiceSaid(n, result))),
        };
        match spoken {
            Ok(speaker) => {
                log::debug!("reading {} characters", piece.text.chars().count());
                v.speaking = Some((n, piece, speaker));
                v.began = Instant::now();
            }
            Err(why) => {
                log::warn!("couldn't start {}: {why}", program.display());
                if piece.question {
                    if let Some(ask) = v.asking.as_mut() {
                        ask.left = true;
                    }
                }
                if !std::mem::replace(&mut v.say_told, true) {
                    self.show_toast(t("voice.say_failed"));
                }
            }
        }
    }

    /// Whether what Flow is reading now may be spoken over
    /// (`voice.interrupt`): a reply, the assistant at work or not, stopped
    /// once the turn heard is understood; a card's question, answered as
    /// it's read, a high-risk one's only before its first yes
    /// (`Asking::answered_as_asked`), and never on an output Flow has heard
    /// itself through (`echoes_on`), so nothing it says itself is taken for
    /// a yes.
    fn spoken_over_may_stop(&self) -> bool {
        let Some(v) = self.voice.as_ref().filter(|v| v.mode) else { return false };
        if !self.config.voice.interrupt {
            return false;
        }
        let piece = v.speaking.as_ref().map(|(_, p, _)| p).or(v.to_say.front());
        match piece {
            Some(p) if p.question => {
                self.config.voice.approve
                    && self.ai.awaiting.is_some()
                    && v.asking.as_ref().is_some_and(|a| a.asking.answered_as_asked() && !a.left)
                    && !self.echoes_on(&v.output, 1)
            }
            // A card come while it's read leaves it listened over, so the
            // microphone isn't closed in the middle of it.
            Some(_) => {
                let reading = v.speaking.is_some();
                reading || (self.ai.awaiting.is_none() && !v.to_say.iter().any(|p| p.question))
            }
            None => false,
        }
    }

    /// Whether Flow has heard itself through `output` `strikes` times
    /// since voice mode came on.
    fn echoes_on(&self, output: &Option<String>, strikes: u8) -> bool {
        self.voice_echoed.iter().any(|(o, n)| o == output && *n >= strikes)
    }

    /// Someone began speaking as Flow read where it may be spoken over: a
    /// reply for a turn, a card's question for its answer.
    fn voice_began_over(&self) -> Option<Over> {
        if !self.spoken_over_may_stop() {
            return None;
        }
        let v = self.voice.as_ref()?;
        let question = v.speaking.as_ref().is_some_and(|(_, p, _)| p.question);
        if v.asked != Some(if question { Purpose::Answer } else { Purpose::Turn }) {
            return None;
        }
        let before = v.last_read.as_ref().filter(|(_, at, _)| at.elapsed() < ECHO_AFTER).map(|(said, ..)| said.as_str());
        // A question is short, and a yes counts: all of it read so far may
        // be heard back.
        let from = if v.speaking.is_some() && !question { v.began.elapsed() } else { Duration::ZERO };
        Some(Over { read: ReadOver::new(before, from), question })
    }

    /// What Flow had just read when someone began speaking over it.
    fn just_read(&self) -> String {
        let Some(v) = self.voice.as_ref() else { return String::new() };
        let before = v.last_read.as_ref().filter(|(_, at, _)| at.elapsed() < ECHO_AFTER).map(|(said, ..)| said.as_str());
        match &v.speaking {
            Some((_, piece, _)) => listen::just_read(before, &piece.text, v.began.elapsed()),
            None => listen::just_read(before, "", Duration::ZERO),
        }
    }

    /// The user's own voice, known by its voiceprint ("mine" mode), over
    /// what Flow reads: a reply's reading stops at once, kept until what
    /// they said is heard; a card's question stops too, what's heard being
    /// its answer.
    fn voice_spoken_over(&mut self) {
        if !self.spoken_over_may_stop() {
            return;
        }
        let said = self.just_read();
        let Some(v) = self.voice.as_mut() else { return };
        let question = v.speaking.as_ref().is_some_and(|(_, p, _)| p.question);
        if question {
            if v.asked != Some(Purpose::Answer) {
                return;
            }
            // Dropping its speaker stops flow-say; the answer counts from here.
            v.speaking = None;
            if let Some(ask) = v.asking.as_mut() {
                ask.read = Some(Instant::now());
                ask.spoken_over = Some(said);
            }
            log::debug!("a card's question was spoken over");
            self.request_redraw();
            return;
        }
        if v.cut.is_some() || v.asked != Some(Purpose::Turn) {
            return;
        }
        let speaking = v.speaking.take().map(|(_, piece, _)| piece);
        let mut pieces: Vec<Piece> = speaking.into_iter().collect();
        // A card's question that came meanwhile is still asked.
        pieces.extend(v.to_say.iter().filter(|p| !p.question).cloned());
        v.to_say.retain(|p| p.question);
        log::debug!("a reply's reading was spoken over");
        v.cut = Some(Cut { said, pieces, output: v.output.clone() });
        self.request_redraw();
    }

    /// Flow heard itself through `output`, which leaves the reading going
    /// on: after `ECHO_STRIKES` (at once where it's `sure`) it listens there
    /// only once it's done reading, until voice mode comes on again, which a
    /// toast says, once. After one, a card's question read there is answered
    /// only once it's been read (`question`: it was one).
    fn heard_itself(&mut self, output: Option<String>, question: bool, sure: bool) {
        let known = self.echoes_on(&output, ECHO_STRIKES);
        log::log!(if known { log::Level::Debug } else { log::Level::Info }, "voice mode heard itself through {output:?}{}", if question { ", asking" } else { "" });
        let strikes = match self.voice_echoed.iter_mut().find(|(o, _)| *o == output) {
            Some((_, n)) => {
                *n = if sure { ECHO_STRIKES.max(n.saturating_add(1)) } else { n.saturating_add(1) };
                *n
            }
            None => {
                let n = if sure { ECHO_STRIKES } else { 1 };
                self.voice_echoed.push((output.clone(), n));
                n
            }
        };
        if known || strikes < ECHO_STRIKES {
            return;
        }
        let words = match &output {
            Some(name) => tf("voice.echo", &[("output", name)]),
            None => t("voice.echo_unnamed").to_string(),
        };
        self.show_toast(words);
    }

    /// A reading stopped for nothing, or for Flow's own voice, read again
    /// from the piece it stopped in.
    fn read_on(&mut self, cut: Cut) {
        let Some(v) = self.voice.as_mut() else { return };
        for piece in cut.pieces.into_iter().rev() {
            v.to_say.push_front(piece);
        }
    }

    // ---- approving by voice -------------------------------------------

    /// The card waiting at `entry`'s question, in Flow's own words after
    /// the card's: its words, Flow's part of them, and whether it's high
    /// risk, which needs two yeses.
    fn card_question(&self, entry: usize) -> Option<(String, String, bool)> {
        let batch = self.tools.as_ref()?;
        let job = batch.jobs.get(batch.current).filter(|j| j.entry == entry)?;
        let JobState::Awaiting { place } = &job.state else { return None };
        let call = job.call.as_ref().ok()?;
        let Some(Entry::Tool(card)) = self.ai.entries.get(entry) else { return None };
        let cwd = place.folder_for(call);
        let high = card.risk == Some(Risk::High) || card.plan || self.own.is_some();
        let (lead, ask) = match call {
            ToolCall::RunCommand { explanation, .. } => (listen::speakable(explanation), t("voice.ask.run").to_string()),
            ToolCall::WorkOnItsOwn { goal, .. } => (listen::speakable(goal), t("voice.ask.own").to_string()),
            ToolCall::Server { name, .. } => {
                let ask = match self.server_tool(name) {
                    Some(tool) => tf("voice.ask.server", &[("tool", &tool.tool), ("server", &tool.server)]),
                    None => t("voice.ask.may_i").to_string(),
                };
                (String::new(), ask)
            }
            _ => (listen::speakable(&card.title), t("voice.ask.may_i").to_string()),
        };
        let flows = if high {
            let why = match &self.own {
                Some(grant) => self.own_asks(call, grant, cwd, place.shells).map(why_words),
                None if card.plan => Some(t("voice.why.own")),
                None => {
                    let none = Grant { goal: String::new(), steps: Vec::new(), admin: false, restart: false, until: Instant::now(), tokens_from: 0, token_limit: 0 };
                    match own::decide(call, &none, cwd, place.shells, |_| false) {
                        Decision::Ask(why) => Some(why_words(why)),
                        _ => None,
                    }
                }
            };
            tf("voice.ask.high", &[("why", &why.unwrap_or(t("voice.why.rated")))])
        } else {
            ask
        };
        let words = if lead.is_empty() { flows.clone() } else { format!("{lead} {flows}") };
        Some((words, flows, high))
    }

    /// A card waiting, asked by voice where it may be; a card answered
    /// meanwhile by the keys, let go, and what Flow was saying of it.
    fn tend_card(&mut self) {
        let waiting = self.ai.awaiting.filter(|_| self.ai.editing.is_none());
        let Some(v) = self.voice.as_mut().filter(|v| v.mode) else { return };
        if let Some(ask) = &v.asking {
            if waiting != Some(ask.entry) {
                v.asking = None;
                v.to_say.retain(|p| !p.question);
                if v.speaking.as_ref().is_some_and(|(_, p, _)| p.question) {
                    v.speaking = None;
                }
            }
        }
        let (Some(entry), true) = (waiting, v.asking.is_none()) else { return };
        // Asked only where flow-say can read it out first.
        if !self.config.voice.approve || listen::installed(listen::SAY, &crate::apps::dir()).is_none() {
            return;
        }
        let Some((words, flows, high)) = self.card_question(entry) else { return };
        let Some(v) = self.voice.as_mut() else { return };
        v.asking = Some(Ask { entry, asking: Asking::new(high), words: flows, read: None, left: false, spoken_over: None });
        v.to_say.push_back(Piece { text: words, question: true });
    }

    /// A card's answer heard.
    fn voice_answered(&mut self, text: &str) {
        // Asked to stop listening: no answer, and the card's left to the keys.
        if listen::ends_voice(text) {
            self.end_voice_by_voice();
            return;
        }
        // A noise, not words: no answer, and no wrong one.
        if !text.chars().any(char::is_alphanumeric) {
            return;
        }
        let asked_over = self.voice.as_ref().and_then(|v| v.over.as_ref()).is_some_and(|over| over.question);
        let said = self.own_words().filter(|_| asked_over);
        let Some(v) = self.voice.as_mut() else { return };
        v.over = None;
        let output = v.output.clone();
        let reading = v.speaking.as_ref().is_some_and(|(_, p, _)| p.question);
        if let Some(said) = said {
            // Said as the question was read, which goes on until it's
            // answered: Flow's own voice, or anything but a yes or a no,
            // leaves it to be read.
            let rest = listen::past_echo(text, &said, false);
            if rest.is_empty() {
                self.heard_itself(output, true, false);
                return;
            }
            let answer = listen::answer(rest);
            if answer.is_none() && reading {
                log::debug!("heard no answer as a card's question was read");
                return;
            }
            if reading {
                log::debug!("a card's question was answered as it was read");
                v.speaking = None;
            }
            let Some(ask) = v.asking.as_mut() else { return };
            let next = ask.asking.heard(answer);
            self.voice_next(next);
            return;
        }
        let Some(ask) = v.asking.as_mut() else { return };
        // The user's voice stopped the question: Flow's own voice taken off.
        let text = match ask.spoken_over.take() {
            Some(said) => {
                let rest = listen::without_echo(text, &said);
                if rest.is_empty() {
                    // Only Flow itself: the question's read again, and
                    // answered once it's been read, from now on.
                    ask.read = None;
                    let entry = ask.entry;
                    let words = self.card_question(entry).map(|(words, ..)| words).unwrap_or_default();
                    if let Some(v) = self.voice.as_mut().filter(|_| !words.is_empty()) {
                        v.to_say.push_front(Piece { text: words, question: true });
                    }
                    self.heard_itself(output, true, false);
                    return;
                }
                rest
            }
            None => text,
        };
        let answer = listen::answer(text);
        let Some(ask) = self.voice.as_mut().and_then(|v| v.asking.as_mut()) else { return };
        let next = ask.asking.heard(answer);
        self.voice_next(next);
    }

    /// What comes after a card's answer, or its wait for one.
    fn voice_next(&mut self, next: Next) {
        let Some(v) = self.voice.as_mut() else { return };
        let Some(ask) = v.asking.as_mut() else { return };
        let (entry, twice) = (ask.entry, ask.asking.high);
        let say = |ask: &mut Ask, key: &str| {
            ask.words = t(key).to_string();
            ask.read = None;
            Piece { text: t(key).to_string(), question: true }
        };
        match next {
            Next::Run => {
                v.asking = None;
                let note = t(if twice { "card.voice_yes_twice" } else { "card.voice_yes" });
                let title = match self.ai.card_mut(entry) {
                    Some(card) => {
                        if !card.detail.is_empty() {
                            card.detail.push('\n');
                        }
                        card.detail.push_str(note);
                        card.title.clone()
                    }
                    None => String::new(),
                };
                self.journal_step(&Step { kind: Some(StepKind::Asked), text: &format!("({} {title})", i18n::english(if twice { "card.voice_yes_twice" } else { "card.voice_yes" })), ..Step::default() });
                self.resolve_approval(Approval::Run);
            }
            Next::Skip => {
                v.asking = None;
                self.resolve_approval(Approval::Skip(None));
            }
            Next::Again => {
                let piece = say(ask, "voice.ask.really");
                v.to_say.push_back(piece);
            }
            Next::Remind => {
                let piece = say(ask, "voice.ask.remind");
                v.to_say.push_back(piece);
            }
            Next::LeaveToCard => {
                let piece = say(ask, "voice.ask.left");
                ask.left = true;
                v.to_say.push_back(Piece { question: false, ..piece });
            }
        }
        self.request_redraw();
    }

    // ---- tending --------------------------------------------------------

    /// What voice needs as Flow waits, in its window: the stops, words heard
    /// sent once their wait's over, a card asked, what waits read, the
    /// microphone opened or closed as `voice::wants` says. Says when it
    /// next needs Flow awake.
    pub(super) fn tend_voice(&mut self, now: Instant) -> Option<Instant> {
        self.voice.as_ref()?;
        if let Some(why) = self.voice_stops(now) {
            self.stop_voice(Some(why));
            return None;
        }
        // Ending, asked by voice: the assistant's reply read first where
        // it asked, then "Voice mode off." said, then it ends.
        let working = self.ai.busy || self.tools.is_some();
        if let Some(v) = self.voice.as_mut() {
            let quiet = v.speaking.is_none() && v.to_say.is_empty();
            if v.ending == Ending::AfterReply && quiet && !working {
                v.ending = Ending::Saying;
                v.to_say.push_back(Piece { text: t("voice.said_off").to_string(), question: false });
            }
        }
        if self.voice.as_ref().is_some_and(|v| v.ending == Ending::Saying && v.speaking.is_none() && v.to_say.is_empty()) {
            self.stop_voice(Some("voice.off_by_voice"));
            return None;
        }
        // The voice settings told the assistant, kept to what they are as
        // Settings, flow_settings or change_voice change them.
        if self.voice_on() {
            let told = listen::settings_told(&self.config.voice, self.voice_profiles.in_use_name());
            if self.voice.as_ref().is_some_and(|v| v.told != told) {
                if let Some(v) = self.voice.as_mut() {
                    v.told = told;
                }
                self.agent.configure(self.agent_settings());
            }
        }
        // flow-listen kept for dictation alone goes once it's been unused a while.
        let idle = Duration::from_secs(match self.config.voice.idle {
            0 => listen::DICTATION_KEPT,
            idle => idle.max(30),
        });
        let no_profiles = self.voice_profiles.profiles.is_empty();
        let v = self.voice.as_mut()?;
        // Only my voice, with no voice learned: Flow learns the first.
        // That's for "mine" alone; a profile added in Settings is learned
        // in any mode.
        let mine = self.config.voice.listen == "mine";
        if v.mode && mine && no_profiles && v.learning.is_none() {
            v.learning = Some(Learning::new(Learn::First));
        } else if !mine && v.learning.as_ref().is_some_and(|l| l.learn == Learn::First) {
            v.learning = None;
        }
        // A switch's phrase or who's speaking, unanswered: their wait counts
        // from when nothing's read or heard.
        let busy_voice = v.speaking.is_some() || !v.to_say.is_empty() || v.speech || v.hearing;
        let mut switch_over = false;
        if let Some(sw) = v.switching.as_mut() {
            if busy_voice {
                sw.since = now;
            } else if now >= sw.since + listen::ANSWER_WAIT {
                switch_over = true;
            }
        }
        let mut who_over = false;
        if let Some(who) = v.who.as_mut() {
            if busy_voice {
                who.since = now;
            } else if now >= who.since + listen::ANSWER_WAIT {
                who_over = true;
            }
        }
        if switch_over {
            v.switching = None;
            log::debug!("a switch's phrase wasn't said");
            self.voice_say(t("voice.switch.timeout").to_string());
        }
        if who_over {
            self.voice_who_unanswered();
        }
        let v = self.voice.as_mut()?;
        if let Dictation::Ending(since) = v.dictate {
            if now >= since + DICTATION_ENDING {
                v.dictate = Dictation::Off;
            }
        }
        if let Talk::Ending(since) = v.talk {
            let quiet = !v.speech && !v.hearing && now >= since + TALK_ENDING;
            if quiet || now >= since + DICTATION_ENDING {
                v.talk = Talk::Up;
            }
        }
        if !v.mode && !v.dictating() && now >= v.used + idle {
            self.stop_voice(None);
            return None;
        }
        // Words kept or typed hold the microphone until the input's sent or emptied.
        if self.ai.input.is_empty() {
            v.kept = false;
            v.heard = None;
            v.spoken = None;
            v.spoken_by = None;
        }
        // Words heard go once the user's paused long enough, and the
        // assistant's done: what was still to be read of it goes unread.
        let send_after = self.config.voice.send_after;
        let working = self.ai.busy || (self.tools.is_some() && self.ai.awaiting.is_none());
        let mut due = None;
        if let Some(at) = v.heard.filter(|_| send_after > 0.0 && !v.kept) {
            let send = at + Duration::from_secs_f32(send_after);
            if v.speech || v.hearing || working {
                due = Some(now + Duration::from_millis(100));
            } else if now >= send {
                v.heard = None;
                v.to_say.retain(|p| p.question);
                if v.speaking.as_ref().is_some_and(|(_, p, _)| !p.question) {
                    v.speaking = None;
                }
                if v.asked.is_some() {
                    v.listener.say(listen::HOLD);
                    (v.asked, v.holding) = (None, true);
                }
                self.submit_ai();
            } else {
                due = Some(send);
            }
        }
        self.tend_card();
        // A card's answer that doesn't come.
        if let Some(ask) = self.voice.as_ref().and_then(|v| v.asking.as_ref()).filter(|a| !a.left) {
            if let Some(read) = ask.read {
                let speaking = self.voice.as_ref().is_some_and(|v| v.speech || v.hearing);
                if now >= read + listen::ANSWER_WAIT && !speaking {
                    let next = self.voice.as_mut().and_then(|v| v.asking.as_mut()).map(|a| a.asking.heard(None));
                    if let Some(next) = next {
                        self.voice_next(next);
                    }
                }
            }
        }
        self.voice_filled(now);
        self.speak_next();
        self.follow_wants(now);
        let v = self.voice.as_ref()?;
        // The idle stop, the lock, and the meter's and the send's frames.
        let quiet = (v.mode && v.asked == Some(Purpose::Turn) && self.config.voice.idle > 0).then(|| v.quiet_since + Duration::from_secs(self.config.voice.idle));
        let answer = v.asking.as_ref().and_then(|a| a.read).map(|read| read + listen::ANSWER_WAIT);
        let lock = Some(v.locked_at + LOCK_EVERY);
        let ending = match v.dictate {
            Dictation::Ending(since) => Some(since + DICTATION_ENDING),
            _ => None,
        };
        let unused = (!v.mode).then_some(v.used + idle);
        // A piece waiting for the microphone to settle.
        let mic = (v.mic_wait.is_some() || v.waits_for_turn()).then(|| now + Duration::from_millis(50));
        // The strip's word on a voice left, until it goes.
        let not_mine = v.not_mine_at.map(|at| at + NOT_MINE_SHOWN).filter(|at| *at > now);
        // A switch's phrase or who's speaking given up.
        let switching = v.switching.as_ref().map(|sw| sw.since + listen::ANSWER_WAIT);
        let who = v.who.as_ref().map(|w| w.since + listen::ANSWER_WAIT);
        [due, quiet, answer, lock, ending, unused, mic, v.listen_after, not_mine, switching, who].into_iter().flatten().min()
    }

    /// Why voice stops on its own now, if it does: put away or minimized,
    /// the screen locked, nobody speaking, the panel closed.
    fn voice_stops(&mut self, now: Instant) -> Option<&'static str> {
        let away = self.window().is_some_and(|w| w.is_minimized() == Some(true) || w.is_visible() == Some(false));
        if away {
            return Some("voice.stopped.away");
        }
        let v = self.voice.as_mut()?;
        if now >= v.locked_at + LOCK_EVERY {
            v.locked_at = now;
            if self.platform.screen_locked() == Some(true) {
                return Some("voice.stopped.locked");
            }
        }
        let v = self.voice.as_ref()?;
        if v.mode && !self.ai.open {
            return Some("voice.off");
        }
        let quiet = Duration::from_secs(self.config.voice.idle);
        let reading = v.speaking.is_some() || !v.to_say.is_empty() || v.cut.is_some();
        // 0 is never: voice mode then listens until Talk's turned off.
        let busy = self.ai.busy || self.tools.is_some();
        if self.config.voice.idle > 0 && v.mode && v.asked == Some(Purpose::Turn) && v.heard.is_none() && !v.speech && !v.hearing && !reading && !busy && now >= v.quiet_since + quiet {
            return Some("voice.stopped.idle");
        }
        None
    }

    /// Speech that has gone on for `voice::FILLED` as Flow reads: the
    /// reading itself, heard back. Left to go on, flow-listen would write
    /// all of it down before it heard what the user says once Flow is done
    /// (90 s for a minute's reading on a busy PC), so it's dropped, and the
    /// microphone's closed until the reading ends.
    fn voice_filled(&mut self, now: Instant) {
        let Some(v) = self.voice.as_mut() else { return };
        if v.speaking.is_none() && v.to_say.is_empty() {
            (v.over_since, v.filled) = (None, false);
        } else if v.speech && !v.filled && now >= *v.over_since.get_or_insert(now) + listen::FILLED {
            v.filled = true;
            log::info!("speech has gone on through {} s of a reading: not listening until it's done", listen::FILLED.as_secs());
        }
    }

    /// The microphone opened or closed as `voice::wants` says.
    fn follow_wants(&mut self, now: Instant) {
        let Some((state, blocked)) = self.voice_now(false) else { return };
        let languages = listen::languages(&self.config.voice.languages, i18n::language(), &self.platform.languages());
        let device = self.config.voice.microphone.clone();
        let voices = self.voice_asks_voices();
        let Some(v) = self.voice.as_mut() else { return };
        let mut want = listen::wants(state);
        // A turn being spoken, or one that stopped a reading, is heard to
        // its end, unless something voice mustn't answer comes in front.
        if want.is_none() && !blocked && !v.filled && v.asked == Some(Purpose::Turn) && (v.speech || v.hearing || v.cut.is_some()) {
            want = Some(Purpose::Turn);
        }
        match (v.asked, want) {
            (Some(a), Some(p)) if a == p => {}
            // The same listen, its words going elsewhere: the microphone
            // isn't closed and opened again, which Bluetooth headphones
            // hear as a cut in what's playing. Dictation's key takes a turn
            // being spoken; anything else waits for it to end.
            (Some(Purpose::Turn), Some(Purpose::Dictate)) => v.asked = Some(Purpose::Dictate),
            (Some(_), Some(_)) if v.speech || v.hearing || v.cut.is_some() => {}
            (Some(_), Some(p)) => v.asked = Some(p),
            (Some(_), None) => {
                v.listener.say(listen::HOLD);
                (v.asked, v.holding, v.speech, v.hearing) = (None, true, false, false);
                // What spoke over a reading goes unheard: one it stopped is left so.
                (v.over, v.cut) = (None, None);
            }
            (None, Some(p)) if !v.holding && v.listen_after.is_none_or(|at| now >= at) && v.listener.say(&listen::listen(&languages, p, &device, voices)) => {
                v.listen_after = None;
                v.asked = Some(p);
                v.asked_voices = voices;
                if p == Purpose::Turn {
                    v.quiet_since = now;
                }
            }
            _ => {}
        }
    }

    /// How things stand for `voice::wants`, and whether something voice
    /// mustn't answer is in front; `next`, as they will once the next
    /// piece waiting is being read.
    fn voice_now(&self, next: bool) -> Option<(listen::Now, bool)> {
        let busy = (self.ai.busy || self.tools.is_some()) && self.ai.awaiting.is_none();
        let blocked = self.menu.is_some()
            || !self.outside.cards.is_empty()
            || !self.servers.asks.is_empty()
            || self.key_dialog.is_some()
            || !self.model_asks.is_empty()
            || self.help.is_some()
            || self.palette.is_some()
            || self.history_panel.is_some()
            || self.ai.editing.is_some()
            || self.ai.model_pick.is_some();
        let over = self.spoken_over_may_stop();
        let needs_voices = self.voice_needs_voices();
        let v = self.voice.as_ref()?;
        let echoes = v.filled || self.echoes_on(&v.output, ECHO_STRIKES);
        // While a reply's being read, a card that came meanwhile waits for
        // its question: the reply's listened over for a turn alone.
        let reply = match next {
            true => v.to_say.front().is_some_and(|p| !p.question),
            false => v.speaking.as_ref().is_some_and(|(_, p, _)| !p.question),
        };
        let state = listen::Now {
            // Only the user's voice, without the voice model: nothing's
            // listened to until it's fetched.
            ready: v.ready && !needs_voices,
            mode: v.mode,
            dictating: v.dictating(),
            busy,
            speaking: next || v.speaking.is_some() || !v.to_say.is_empty(),
            over,
            echoes,
            card: self.ai.awaiting.is_some() && !reply,
            card_asked: v.asking.as_ref().is_some_and(|a| a.read.is_some() && !a.left),
            blocked,
            held: v.kept,
            key_mode: self.config.voice.listen == "key",
            key_held: v.talk != Talk::Up,
            ending: v.ending != Ending::No,
        };
        Some((state, blocked))
    }

    // ---- what's drawn -----------------------------------------------------

    /// Voice as the title bar's pill and the panel's strip draw it.
    pub(super) fn voice_view(&self) -> Option<ui::VoiceView> {
        let v = self.voice.as_ref()?;
        let listening = v.asked.is_some() && v.open;
        let pill = if v.asked == Some(Purpose::Dictate) && listening {
            ui::VoicePill::Dictating
        } else if v.speaking.is_some() {
            ui::VoicePill::Speaking
        } else if listening {
            ui::VoicePill::Listening
        } else if v.mode {
            ui::VoicePill::On
        } else {
            return None;
        };
        let send_after = self.config.voice.send_after;
        let mut sending = None;
        let busy = (self.ai.busy || self.tools.is_some()) && self.ai.awaiting.is_none();
        let by_name = self.config.voice.listen == "name";
        let weighs = self.voice_weighs();
        // The profile in use, named where there's a choice of them.
        let named = self.voice_profiles.in_use_name().filter(|_| weighs || self.voice_profiles.profiles.len() > 1);
        let strip = if let (Some(bytes), None) = (v.missing, v.fetching) {
            tf("voice.strip.fetch", &[("size", &megabytes(bytes))])
        } else if self.voice_needs_voices() && v.fetching.is_none() {
            let key = if v.voices_trouble.is_some() { "voice.strip.fetch_voices_again" } else { "voice.strip.fetch_voices" };
            tf(key, &[("size", &megabytes(listen::VOICE_MODEL_BYTES))])
        } else if let Some((done, of)) = v.fetching {
            let key = if v.fetching_voices { "voice.strip.fetching_voices" } else { "voice.strip.fetching" };
            tf(key, &[("percent", &(done * 100).checked_div(of).unwrap_or(0))])
        } else if !v.ready {
            t("voice.strip.starting").to_string()
        } else if let Some(ask) = v.asking.as_ref().filter(|a| !a.left) {
            if ask.read.is_some() && listening && by_name {
                tf("voice.strip.answer_named", &[("question", &ask.words)])
            } else if ask.read.is_some() && listening {
                tf("voice.strip.answer", &[("question", &ask.words)])
            } else {
                ask.words.clone()
            }
        } else if v.asking.as_ref().is_some_and(|a| a.left) {
            t("voice.strip.left").to_string()
        } else if let Some(sw) = v.switching.as_ref() {
            tf("voice.strip.say", &[("phrase", &sw.phrase)])
        } else if let Some(who) = v.who.as_ref() {
            let question = match (who.like, self.voice_profiles.in_use()) {
                (Some(i), _) if !who.again => tf("voice.who.like", &[("name", &self.voice_profiles.profiles[i].name)]),
                (None, Some(u)) if !who.again => tf("voice.who.not", &[("name", &self.voice_profiles.profiles[u].name)]),
                _ => t("voice.who.who").to_string(),
            };
            tf("voice.strip.who", &[("question", &question)])
        } else if v.speaking.is_some() {
            let over = v.asked == Some(Purpose::Turn) && self.spoken_over_may_stop();
            t(match over {
                true if v.over.is_some() && (v.speech || v.hearing) => "voice.strip.hearing_over",
                true => "voice.strip.speaking_over",
                false => "voice.strip.speaking",
            })
            .to_string()
        } else if let Some(learning) = v.learning.as_ref().filter(|_| v.mode) {
            let n = learning.prints.len() + 1;
            let sentence = t(&format!("voice.learn.{n}"));
            let name = match &learning.learn {
                Learn::First => None,
                Learn::New(name) => Some(name.clone()),
                Learn::Again(i) => self.voice_profiles.profiles.get(*i).map(|p| p.name.clone()),
            };
            let prompt = match name {
                Some(name) => tf("voice.strip.learn_named", &[("name", &name), ("n", &n), ("of", &listen::LEARN_SENTENCES), ("sentence", &sentence)]),
                None => tf("voice.strip.learn", &[("n", &n), ("of", &listen::LEARN_SENTENCES), ("sentence", &sentence)]),
            };
            match learning.note {
                Some(note) => format!("{} {prompt}", t(note)),
                None => prompt,
            }
        } else if v.asked == Some(Purpose::Dictate) {
            t(if v.hearing { "voice.strip.hearing" } else { "voice.strip.dictating" }).to_string()
        } else if let Some(at) = v.heard.filter(|_| !v.kept) {
            if send_after > 0.0 && (self.ai.busy || (self.tools.is_some() && self.ai.awaiting.is_none())) {
                t("voice.strip.after_work").to_string()
            } else if send_after > 0.0 {
                let left = (send_after - at.elapsed().as_secs_f32()).max(0.0);
                sending = Some(left / send_after);
                tf("voice.strip.sending", &[("seconds", &format!("{left:.1}"))])
            } else {
                t("voice.strip.enter").to_string()
            }
        } else if v.kept {
            t("voice.strip.kept").to_string()
        } else if v.hearing {
            t("voice.strip.hearing").to_string()
        } else if listening && weighs && v.voices_trouble == Some("voice.strip.voices_failed") {
            t("voice.strip.voices_failed").to_string()
        } else if listening && weighs && v.not_mine_at.is_some_and(|at| at.elapsed() < NOT_MINE_SHOWN) {
            t("voice.strip.not_yours").to_string()
        } else if listening && busy {
            t("voice.strip.listening_working").to_string()
        } else if listening && by_name {
            t("voice.strip.by_name").to_string()
        } else if listening && weighs {
            match named {
                Some(name) => tf("voice.strip.mine_named", &[("name", &name)]),
                None => t("voice.strip.mine").to_string(),
            }
        } else if listening {
            match named {
                Some(name) => tf("voice.strip.listening_named", &[("name", &name)]),
                None => t("voice.strip.listening").to_string(),
            }
        } else if v.mode && self.config.voice.listen == "key" {
            match crate::keys::bound().chords(Command::HoldToTalk).first() {
                Some(_) => tf("voice.strip.hold_key", &[("key", &crate::keys::label(Command::HoldToTalk))]),
                None => t("voice.strip.no_key").to_string(),
            }
        } else if busy {
            t("voice.strip.waiting").to_string()
        } else {
            t("voice.strip.paused").to_string()
        };
        Some(ui::VoiceView {
            pill,
            mode: v.mode,
            strip,
            level: listening.then_some(v.level),
            fetch: self.voice_asks_fetch(),
            sending,
            spoken: v.heard.is_some() && !v.kept,
        })
    }

    /// For snapshots: voice mode as it shows, made up, hearing and saying
    /// nothing (`voice.png`, `voice-approve.png`), all put back after.
    pub(super) fn show_voice(&mut self, heard: &std::path::Path, approve: &std::path::Path) {
        let entries = std::mem::replace(
            &mut self.ai.entries,
            vec![
                Entry::User("what's using the most disk in my home folder?".into()),
                Entry::Assistant("Your Downloads folder, at 41 GB, most of it three disk images from last year. Library comes next, at 18 GB.".into()),
            ],
        );
        let input = std::mem::take(&mut self.ai.input);
        let awaiting = self.ai.awaiting.take();
        let (open, focus) = (self.ai.open, self.ai.focus);
        if !self.ai.open {
            self.toggle_ai();
        }
        self.ai.focus = true;
        self.ai.input.set("Move the disk images to the external drive, then empty the trash.");
        self.voice_shown = Some(ui::VoiceView {
            pill: ui::VoicePill::Listening,
            mode: true,
            strip: tf("voice.strip.sending", &[("seconds", &"1.2")]),
            level: Some(0.45),
            fetch: false,
            sending: Some(0.8),
            spoken: true,
        });
        self.capture(heard, true);
        // A high-risk command's card waiting, asked a second time.
        self.ai.input = crate::panel_input::Input::default();
        self.ai.entries.push(Entry::User("Move the disk images to the external drive, then empty the trash.".into()));
        self.ai.entries.push(Entry::Assistant("I'll move the three images, then empty the trash, which can't be undone.".into()));
        self.ai.entries.push(Entry::Tool(ToolCard {
            title: "rm -rf ~/.Trash/*".into(),
            command: Some("rm -rf ~/.Trash/*".into()),
            detail: "Empties the trash for good.".into(),
            risk: Some(Risk::High),
            status: CardStatus::Waiting,
            result: String::new(),
            started: None,
            plan: false,
            undo: None,
        }));
        self.ai.awaiting = Some(self.ai.entries.len() - 1);
        self.voice_shown = Some(ui::VoiceView {
            pill: ui::VoicePill::Listening,
            mode: true,
            strip: tf("voice.strip.answer", &[("question", &t("voice.ask.really"))]),
            level: Some(0.1),
            fetch: false,
            sending: None,
            spoken: false,
        });
        self.capture(approve, true);
        self.voice_shown = None;
        self.ai.entries = entries;
        self.ai.awaiting = awaiting;
        self.ai.input = input;
        if self.ai.open != open {
            self.toggle_ai();
        }
        self.ai.focus = focus;
    }

    /// For snapshots: Settings' Voice with three made-up voice profiles,
    /// one in use, Only my voice on (`settings-voice-profiles.png`), all
    /// put back after.
    pub(super) fn show_voice_profiles(&mut self, path: &std::path::Path) {
        let was_open = settings::Section::Voice.open(&self.config);
        settings::Section::Voice.set_open(&mut self.config, true);
        let listen = std::mem::replace(&mut self.config.voice.listen, "mine".into());
        let print = |x: f32| vec![vec![x, 1.0 - x]; listen::LEARN_SENTENCES];
        let made_up = |name: &str, also: &[&str], x: f32, later: usize| profiles::Profile {
            name: name.into(),
            also: also.iter().map(|a| a.to_string()).collect(),
            model: listen::VOICE_MODEL.into(),
            prints: print(x),
            later: vec![vec![x, 1.0 - x]; later],
            keeps: profiles::ProfileVoice::default(),
        };
        let shown = Profiles { active: Some("Sam".into()), profiles: vec![made_up("Sam", &[], 0.9, 3), made_up("Aki", &["アキ"], 0.5, 0), made_up("Robin", &[], 0.1, 0)] };
        let kept = std::mem::replace(&mut self.voice_profiles, shown);
        let at = settings::rows(&self.settings_entries()).iter().position(|r| r.id == SettingId::VoiceProfile(1)).unwrap_or(0);
        self.menu = Some(SettingsMenu { selected: at, ..SettingsMenu::default() });
        self.capture(path, true);
        self.menu = None;
        self.voice_profiles = kept;
        self.config.voice.listen = listen;
        settings::Section::Voice.set_open(&mut self.config, was_open);
    }

    // ---- Settings' microphones ------------------------------------------

    /// Asks `flow-listen --devices` for the microphones on a thread of its
    /// own, for Settings' Microphone row, where flow-listen is installed.
    pub(super) fn ask_microphones(&self) {
        let Some(program) = listen::installed(listen::LISTEN, &crate::apps::dir()) else { return };
        if self.snapshot.is_some() {
            return;
        }
        let waker = self.waker.clone();
        let ask = move || {
            let listed = listen::command(&program).arg("--devices").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
            let names = match listed {
                Ok(out) if out.status.success() => microphones(&String::from_utf8_lossy(&out.stdout)),
                _ => Vec::new(),
            };
            waker.send(UserEvent::VoiceDevices(names));
        };
        if let Err(why) = std::thread::Builder::new().name("flow-voice-devices".into()).spawn(ask) {
            log::warn!("couldn't ask for the microphones: {why}");
        }
    }
}

/// The microphones `flow-listen --devices` lists, a line each, the
/// default marked with `*`: their names.
pub(super) fn microphones(listed: &str) -> Vec<String> {
    listed.lines().map(|line| line.strip_prefix('*').unwrap_or(line).trim().to_string()).filter(|name| !name.is_empty()).collect()
}

/// `own::Why`'s reason in the words Flow says aloud.
fn why_words(why: own::Why) -> &'static str {
    t(match why {
        own::Why::Admin => "voice.why.admin",
        own::Why::Restart => "voice.why.restart",
        own::Why::Always => "voice.why.always",
        own::Why::Unclear => "voice.why.unclear",
        own::Why::Secret => "voice.why.secret",
        own::Why::Plan => "voice.why.own",
        own::Why::Server => "voice.why.server",
    })
}

/// Bytes as megabytes, as the model's size is said.
fn megabytes(bytes: u64) -> String {
    format!("{} MB", (bytes + 500_000) / 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_listens_devices_are_read_as_names() {
        assert_eq!(microphones("* MacBook Pro Microphone\n  USB Mic\n\n  Zoom Audio\n"), ["MacBook Pro Microphone", "USB Mic", "Zoom Audio"]);
    }

    #[test]
    fn the_models_size_is_said_in_megabytes() {
        assert_eq!(megabytes(574_926_293), "575 MB");
    }
}
