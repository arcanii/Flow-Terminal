//! Voice profiles (`docs/design/voice-profiles.md`): several people's
//! voices, each with the voice settings they like, one in use. Switching
//! by voice ("this is Sam", a phrase said back and weighed), another voice
//! asked about ("who is speaking?"), a voice reconfirmed and adjusted.
//! A convenience, never a lock: a voice like Sam's, or a recording of it,
//! passes, so a profile unlocks nothing; it only chooses how Flow reads
//! and listens. All of it without a window, so it's tested alone.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{cosine, echo_words, is_japanese, mean, phrases, VOICE_MODEL};
use crate::config::VoiceConfig;

/// Profiles kept at most.
pub const MOST_PROFILES: usize = 8;
/// A profile's name, in characters, at most.
pub const NAME_MOST: usize = 40;
/// How alike a phrase's voice must be to a profile's to switch to it: a
/// voice's sentence scored 0.83 to 0.94 against its others, another
/// voice's at most 0.35 (2026-12-19), so 60 % lets the right person
/// through with room to spare.
pub const SWITCH_AT: f32 = 0.60;
/// And how far ahead of the next likest profile, so two alike voices
/// (flow-say's Bella and Heart, 0.72) aren't taken for each other.
pub const SWITCH_AHEAD: f32 = 0.10;
/// The voiceprints of reconfirmed turns kept besides the four learned.
pub const LATER_KEPT: usize = 8;
/// How long Flow asks about no voice again after nobody answered.
pub const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);
/// The phrases to say back, `voice.switch.phrase.1` and on.
pub const PHRASES: usize = 8;

/// The `[voice]` settings a profile keeps as its own: how Flow reads to
/// a person and hears them. Listen, Voice match, Approve by voice, Speak
/// to interrupt, the microphone, the model and Stop after stay the
/// computer's.
pub const PROFILE_KEYS: [&str; 11] = [
    "voice.english",
    "voice.japanese",
    "voice.chinese",
    "voice.french",
    "voice.spanish",
    "voice.italian",
    "voice.portuguese",
    "voice.hindi",
    "voice.languages",
    "voice.send_after",
    "voice.read_aloud",
];

/// A profile's own voice settings, `PROFILE_KEYS`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ProfileVoice {
    pub english: String,
    pub japanese: String,
    pub chinese: String,
    pub french: String,
    pub spanish: String,
    pub italian: String,
    pub portuguese: String,
    pub hindi: String,
    pub languages: String,
    pub send_after: f32,
    pub read_aloud: bool,
}

impl Default for ProfileVoice {
    fn default() -> Self {
        Self::of(&VoiceConfig::default())
    }
}

impl ProfileVoice {
    /// What `config` holds of a profile's settings.
    pub fn of(config: &VoiceConfig) -> Self {
        Self {
            english: config.english.clone(),
            japanese: config.japanese.clone(),
            chinese: config.chinese.clone(),
            french: config.french.clone(),
            spanish: config.spanish.clone(),
            italian: config.italian.clone(),
            portuguese: config.portuguese.clone(),
            hindi: config.hindi.clone(),
            languages: config.languages.clone(),
            send_after: config.send_after,
            read_aloud: config.read_aloud,
        }
    }

    /// Put on `config`, the rest of it left as it is.
    pub fn put_on(&self, config: &mut VoiceConfig) {
        config.english = self.english.clone();
        config.japanese = self.japanese.clone();
        config.chinese = self.chinese.clone();
        config.french = self.french.clone();
        config.spanish = self.spanish.clone();
        config.italian = self.italian.clone();
        config.portuguese = self.portuguese.clone();
        config.hindi = self.hindi.clone();
        config.languages = self.languages.clone();
        config.send_after = self.send_after;
        config.read_aloud = self.read_aloud;
    }
}

/// One person's voice profile.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub name: String,
    /// Other spellings it's heard as ("アキ" for Aki).
    #[serde(default)]
    pub also: Vec<String>,
    /// The voice model its voiceprints were made by.
    pub model: String,
    /// The voiceprints of the four sentences it was learned from.
    pub prints: Vec<Vec<f32>>,
    /// Those of turns reconfirmed since, newest last, at most `LATER_KEPT`.
    #[serde(default)]
    pub later: Vec<Vec<f32>>,
    #[serde(default)]
    pub keeps: ProfileVoice,
}

impl Profile {
    /// How alike `print` is to this voice: its cosine with the mean of all
    /// its voiceprints, from -1 to 1.
    pub fn likeness(&self, print: &[f32]) -> f32 {
        let all: Vec<Vec<f32>> = self.prints.iter().chain(&self.later).cloned().collect();
        cosine(&mean(&all), print)
    }

    /// Reconfirmed turns' voiceprints added, the oldest of them going past
    /// `LATER_KEPT`; the four learned stay.
    pub fn adjust(&mut self, prints: impl IntoIterator<Item = Vec<f32>>) {
        let length = self.prints.first().map_or(0, Vec::len);
        self.later.extend(prints.into_iter().filter(|p| p.len() == length && p.iter().all(|x| x.is_finite())));
        let over = self.later.len().saturating_sub(LATER_KEPT);
        self.later.drain(..over);
    }

    /// Its name and the other spellings it's heard as.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.also.iter().map(String::as_str))
    }

    /// Whether it can be weighed: made by this voice model, every
    /// voiceprint the same length and whole.
    fn whole(&self) -> bool {
        let length = self.prints.first().map_or(0, Vec::len);
        self.model == VOICE_MODEL && length > 0 && self.prints.iter().chain(&self.later).all(|p| p.len() == length && p.iter().all(|x| x.is_finite())) && !self.name.trim().is_empty()
    }
}

/// Every profile, and the one in use, by name.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profiles {
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
}

/// Why a profile's name wasn't taken, as the toast's locale key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Empty,
    TooLong,
    Taken,
    TooMany,
}

impl Refused {
    pub fn words(self) -> &'static str {
        match self {
            Refused::Empty => "voice.profile.refused.empty",
            Refused::TooLong => "voice.profile.refused.long",
            Refused::Taken => "voice.profile.refused.taken",
            Refused::TooMany => "voice.profile.refused.many",
        }
    }
}

impl Profiles {
    /// The profile in use, by its place.
    pub fn in_use(&self) -> Option<usize> {
        let active = self.active.as_deref()?;
        self.profiles.iter().position(|p| same_name(&p.name, active))
    }

    /// Its name.
    pub fn in_use_name(&self) -> Option<&str> {
        self.in_use().map(|i| self.profiles[i].name.as_str())
    }

    /// Profile `i` taken up: the settings `config` holds kept into the
    /// profile in use, then `i`'s put on `config`.
    pub fn wear(&mut self, i: usize, config: &mut VoiceConfig) {
        if i >= self.profiles.len() {
            return;
        }
        self.keep(config);
        self.profiles[i].keeps.put_on(config);
        self.active = Some(self.profiles[i].name.clone());
    }

    /// The settings `config` holds kept into the profile in use: whether
    /// they changed it.
    pub fn keep(&mut self, config: &VoiceConfig) -> bool {
        let Some(i) = self.in_use() else { return false };
        let now = ProfileVoice::of(config);
        if self.profiles[i].keeps == now {
            return false;
        }
        self.profiles[i].keeps = now;
        true
    }

    /// A voice learned from `prints`, named from `typed` ("Aki, アキ"): a
    /// new profile, starting from the settings in force, in use now.
    pub fn add(&mut self, typed: &str, prints: Vec<Vec<f32>>, config: &VoiceConfig) -> Result<usize, Refused> {
        if self.profiles.len() >= MOST_PROFILES {
            return Err(Refused::TooMany);
        }
        let (name, also) = self.names_free(typed, None)?;
        self.keep(config);
        self.profiles.push(Profile { name: name.clone(), also, model: VOICE_MODEL.to_string(), prints, later: Vec::new(), keeps: ProfileVoice::of(config) });
        self.active = Some(name);
        Ok(self.profiles.len() - 1)
    }

    /// Profile `i` named afresh from `typed`.
    pub fn rename(&mut self, i: usize, typed: &str) -> Result<(), Refused> {
        if i >= self.profiles.len() {
            return Err(Refused::Empty);
        }
        let (name, also) = self.names_free(typed, Some(i))?;
        if self.in_use() == Some(i) {
            self.active = Some(name.clone());
        }
        (self.profiles[i].name, self.profiles[i].also) = (name, also);
        Ok(())
    }

    /// Profile `i` learned afresh from `prints`, the later ones gone too.
    pub fn relearn(&mut self, i: usize, prints: Vec<Vec<f32>>) {
        if let Some(p) = self.profiles.get_mut(i) {
            (p.prints, p.later, p.model) = (prints, Vec::new(), VOICE_MODEL.to_string());
        }
    }

    /// Profile `i` forgotten; none in use where it was.
    pub fn forget(&mut self, i: usize) -> Option<Profile> {
        if i >= self.profiles.len() {
            return None;
        }
        if self.in_use() == Some(i) {
            self.active = None;
        }
        Some(self.profiles.remove(i))
    }

    /// The names typed (the first its name, the rest other spellings),
    /// where none is another profile's.
    fn names_free(&self, typed: &str, except: Option<usize>) -> Result<(String, Vec<String>), Refused> {
        let names: Vec<String> = typed.split([',', '、', '，']).map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|n| !n.is_empty()).collect();
        let Some(name) = names.first().cloned() else { return Err(Refused::Empty) };
        if names.iter().any(|n| n.chars().count() > NAME_MOST) {
            return Err(Refused::TooLong);
        }
        let taken = self.profiles.iter().enumerate().filter(|(i, _)| Some(*i) != except).any(|(_, p)| p.names().any(|have| names.iter().any(|n| same_name(n, have))));
        if taken {
            return Err(Refused::Taken);
        }
        Ok((name, names[1..].to_vec()))
    }
}

/// Two names as the same, case and accents aside.
fn same_name(a: &str, b: &str) -> bool {
    plain_name(a) == plain_name(b)
}

/// Where the profiles are kept, beside config.toml.
pub fn profiles_path() -> PathBuf {
    crate::config::config_dir().join("voice-profiles.json")
}

/// The profiles kept at `path`; where there's no such file, the voice
/// learned before profiles (`old`, `voiceprint.json`) as the first, named
/// `first_name`, with `config`'s settings, and true; none, where neither
/// is. A profile that can't be weighed (another model's) is left out.
pub fn read_profiles(path: &Path, old: &Path, first_name: &str, config: &VoiceConfig) -> (Profiles, bool) {
    match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Profiles>(&text) {
            Ok(mut read) => {
                read.profiles.retain(|p| {
                    let whole = p.whole();
                    if !whole {
                        log::warn!("{}: left out a voice profile that can't be weighed", path.display());
                    }
                    whole
                });
                read.profiles.truncate(MOST_PROFILES);
                if read.in_use().is_none() {
                    read.active = None;
                }
                (read, false)
            }
            Err(why) => {
                log::warn!("{}: {why}", path.display());
                (Profiles::default(), false)
            }
        },
        Err(_) => match super::read_voiceprint(old) {
            Some(print) => {
                let first = Profile { name: first_name.to_string(), also: Vec::new(), model: print.model, prints: print.prints, later: Vec::new(), keeps: ProfileVoice::of(config) };
                (Profiles { active: Some(first.name.clone()), profiles: vec![first] }, true)
            }
            None => (Profiles::default(), false),
        },
    }
}

/// `profiles` kept at `path`, readable by the user alone, written whole
/// then put in place.
pub fn keep_profiles(path: &Path, profiles: &Profiles) -> std::io::Result<()> {
    let text = serde_json::to_string(profiles).map_err(std::io::Error::other)?;
    write_private(path, &text)
}

/// `text` written to `path` for the user alone (0600), whole, then renamed
/// into place.
pub(super) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = path.with_extension("json.part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&part)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&part, path)
}

// ---- names heard --------------------------------------------------------

/// A name as compared: lowercase, accents aside, letters and digits alone.
fn plain_name(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'ç' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'š' => 's',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            'ž' => 'z',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// How many letters apart two words are: added, dropped or changed.
fn letters_apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (before + usize::from(x != y)).min(row[j] + 1).min(here + 1);
            before = here;
        }
    }
    row[b.len()]
}

/// How far `heard` is from the nearest of `profile`'s names, where it's
/// one of them as Whisper may write it: the same, case and accents aside,
/// or one letter off in a name of three to five letters, two in a longer
/// one ("Robyn" for Robin). Loose, since the voice decides, not the name.
fn name_apart(heard: &str, profile: &Profile) -> Option<usize> {
    let heard = plain_name(heard);
    if heard.is_empty() {
        return None;
    }
    profile
        .names()
        .filter_map(|name| {
            let name = plain_name(name);
            let room = match name.chars().count() {
                0..=2 => 0,
                3..=5 => 1,
                _ => 2,
            };
            let apart = letters_apart(&heard, &name);
            (apart <= room).then_some(apart)
        })
        .min()
}

/// The profile `heard` names: the nearest, where only one is that near.
fn profile_named(heard: &str, profiles: &Profiles) -> Option<usize> {
    let near: Vec<(usize, usize)> = profiles.profiles.iter().enumerate().filter_map(|(i, p)| name_apart(heard, p).map(|d| (d, i))).collect();
    let best = near.iter().map(|(d, _)| *d).min()?;
    match near.iter().filter(|(d, _)| *d == best).collect::<Vec<_>>().as_slice() {
        [(_, i)] => Some(*i),
        _ => None,
    }
}

/// A turn as plain words: lowercase, punctuation as spaces, one space
/// between words, `’` as `'`.
fn spaced(heard: &str) -> String {
    let lower = heard.to_lowercase().replace('’', "'");
    let words: String = lower.chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A turn with no spaces at all, as Whisper writes Japanese.
fn squashed(heard: &str) -> String {
    spaced(heard).replace(' ', "")
}

/// What fills `{n}` where the turn is `before` + a name + `after`, a name
/// of one to three words.
fn name_between<'a>(turn: &'a str, before: &str, after: &str) -> Option<&'a str> {
    let name = turn.strip_prefix(before)?.strip_suffix(after)?.trim();
    let words = name.split(' ').count();
    (!name.is_empty() && words <= 3).then_some(name)
}

/// How English names a person in a turn, `{n}` between each pair.
const NAMING: [(&str, &str); 16] = [
    ("this is ", " speaking"),
    ("this is ", ""),
    ("it's ", ""),
    ("its ", ""),
    ("it is ", ""),
    ("", " here"),
    ("", " speaking"),
    ("i'm ", ""),
    ("im ", ""),
    ("i am ", ""),
    ("my name is ", ""),
    ("it was ", ""),
    ("that was ", ""),
    ("hi it's ", ""),
    ("hi this is ", ""),
    ("hello it's ", ""),
];

/// And Japanese, after taking off what may come before.
const NAMING_JAPANESE: [&str; 6] = ["です", "でーす", "だよ", "だ", "ですよ", "と申します"];
const BEFORE_JAPANESE: [&str; 5] = ["こちらは", "私は", "わたしは", "僕は", "ぼくは"];
const HONORIFICS: [&str; 3] = ["さん", "ちゃん", "くん"];

/// How English asks to switch, `{n}` between each pair.
const SWITCHING: [(&str, &str); 12] = [
    ("this is ", " speaking"),
    ("this is ", ""),
    ("it's ", ""),
    ("it is ", ""),
    ("", " here"),
    ("switch to ", ""),
    ("switch to ", "'s voice"),
    ("switch to ", "'s profile"),
    ("switch profile to ", ""),
    ("switch profiles to ", ""),
    ("change profile to ", ""),
    ("use ", "'s profile"),
];
const SWITCHING_JAPANESE: [&str; 9] = ["です", "でーす", "に切り替えて", "に切り替えてください", "に切り替え", "のプロフィールに切り替えて", "のプロフィールにして", "のプロフィール", "に変えて"];

/// Asking to switch with no name.
const SWITCH_ANYONE: [&str; 14] = [
    "switch profile",
    "switch profiles",
    "switch voice profile",
    "switch voice profiles",
    "change profile",
    "change profiles",
    "change voice profile",
    "switch user",
    "switch users",
    "change user",
    "プロフィールを切り替えて",
    "プロフィール切り替え",
    "プロフィールを変えて",
    "ユーザーを切り替えて",
];

/// What a turn asking to switch profile names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchAsk {
    /// A profile, by its place.
    To(usize),
    /// None: whoever's voice it is.
    Anyone,
}

/// A whole turn that asks to switch profile ("this is Sam", "switch to
/// Sam's profile", "サムです", "switch profiles"), and whom it names; none
/// for anything else, and for a name that's no profile's ("this is
/// great", "そうです"), so ordinary speech starts nothing.
pub fn switch_asked(heard: &str, profiles: &Profiles) -> Option<SwitchAsk> {
    if profiles.profiles.is_empty() {
        return None;
    }
    let turn = without_please(&spaced(heard));
    let squashed = squashed(heard);
    if SWITCH_ANYONE.iter().any(|w| *w == turn || w.replace(' ', "") == squashed) {
        return Some(SwitchAsk::Anyone);
    }
    for (before, after) in SWITCHING {
        if let Some(i) = name_between(&turn, before, after).and_then(|n| profile_named(n, profiles)) {
            return Some(SwitchAsk::To(i));
        }
    }
    japanese_name(&squashed, &SWITCHING_JAPANESE).and_then(|n| profile_named(&n, profiles)).map(SwitchAsk::To)
}

/// A turn with "please" taken off either end.
fn without_please(turn: &str) -> String {
    let turn = turn.strip_prefix("please ").unwrap_or(turn);
    turn.strip_suffix(" please").unwrap_or(turn).to_string()
}

/// The name in a Japanese turn ending in one of `endings`, what may come
/// before it and an honorific taken off.
fn japanese_name(squashed: &str, endings: &[&str]) -> Option<String> {
    if !squashed.chars().any(is_japanese) {
        return None;
    }
    let mut longest: Option<&str> = None;
    for ending in endings {
        if let Some(name) = squashed.strip_suffix(ending) {
            // The longest ending wins: "に切り替えてください" over "に切り替え…".
            if longest.is_none_or(|l| name.len() < l.len()) {
                longest = Some(name);
            }
        }
    }
    let mut name = longest?;
    for before in BEFORE_JAPANESE {
        name = name.strip_prefix(before).unwrap_or(name);
    }
    for honorific in HONORIFICS {
        name = name.strip_suffix(honorific).unwrap_or(name);
    }
    (!name.is_empty()).then(|| name.to_string())
}

// ---- the phrase said back -----------------------------------------------

/// Whether `heard` says `phrase`, near enough: three quarters of its words
/// there (Chinese and Japanese compared in pairs, as Flow's echo is), so
/// the TV going on meanwhile isn't taken for it.
pub fn said_phrase(heard: &str, phrase: &str) -> bool {
    let want = echo_words(phrase);
    if want.is_empty() {
        return false;
    }
    let got = echo_words(heard);
    let found = want.iter().filter(|w| got.contains(w)).count();
    found * 4 >= want.len() * 3
}

/// Which of `PHRASES` to ask for: one picked at random.
pub fn pick_phrase() -> usize {
    let mut byte = [0u8; 1];
    let random = match getrandom::fill(&mut byte) {
        Ok(()) => byte[0] as usize,
        Err(_) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize),
    };
    random % PHRASES + 1
}

/// Why a voice wasn't taken for a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoMatch {
    /// Not like enough, or likest another than the one named.
    Unlike,
    /// Like two profiles nearly alike: `likest` and `next`.
    CantTell { likest: usize, next: usize },
}

/// The profile a voice is, weighed against every profile: the likest, at
/// least `bar` like it, and `SWITCH_AHEAD` ahead of the next; where a
/// profile was `named`, only that one.
pub fn switch_to(profiles: &[Profile], print: &[f32], named: Option<usize>, bar: f32) -> Result<usize, NoMatch> {
    let mut alike: Vec<(f32, usize)> = profiles.iter().enumerate().map(|(i, p)| (p.likeness(print), i)).collect();
    alike.sort_by(|a, b| b.0.total_cmp(&a.0));
    let Some(&(best, likest)) = alike.first() else { return Err(NoMatch::Unlike) };
    if best < bar || named.is_some_and(|n| n != likest) {
        return Err(NoMatch::Unlike);
    }
    match alike.get(1) {
        Some(&(second, next)) if best - second < SWITCH_AHEAD => Err(NoMatch::CantTell { likest, next }),
        _ => Ok(likest),
    }
}

/// Another profile's voice than the one in use, for "You sound like Aki.
/// Is this Aki speaking?", by the switch's bar.
pub fn sounds_like(profiles: &[Profile], print: &[f32], in_use: Option<usize>) -> Option<usize> {
    switch_to(profiles, print, None, SWITCH_AT).ok().filter(|i| Some(*i) != in_use)
}

/// A voice learned from `prints` too like another profile's for a switch
/// to tell them apart: that profile, where one is (`except` passed over,
/// a profile being learned again).
pub fn alike_profile(profiles: &[Profile], prints: &[Vec<f32>], except: Option<usize>) -> Option<usize> {
    if prints.is_empty() {
        return None;
    }
    let own = mean(prints);
    profiles.iter().enumerate().filter(|(i, _)| Some(*i) != except).find_map(|(i, p)| {
        let gap: f32 = prints.iter().map(|print| cosine(&own, print) - p.likeness(print)).sum::<f32>() / prints.len() as f32;
        (gap < SWITCH_AHEAD).then_some(i)
    })
}

// ---- who's speaking ------------------------------------------------------

/// An answer to "who is speaking?" or "is this Aki speaking?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Yes,
    No,
    /// The person whose profile is in use ("it's me", or its name).
    Me,
    /// Another profile, by its place.
    Named(usize),
    /// A name that's no profile's, as heard.
    Unknown(String),
    /// Nobody: the TV, never mind.
    Nobody,
    /// Anything else.
    Unclear,
}

const NOBODY: [&str; 34] = [
    "nobody", "no one", "noone", "no body", "nobody's there", "no one's there", "no one is speaking", "nobody is speaking", "nothing", "that's the tv",
    "that was the tv", "it's the tv", "it was the tv", "the tv", "tv", "that's the television", "the television", "that's the radio", "the radio",
    "ignore it", "ignore that", "never mind", "nevermind", "forget it", "誰でもない", "誰もいない", "誰も", "テレビ", "テレビです", "テレビだよ", "ラジオ",
    "気にしないで", "無視して", "なんでもない",
];

const ME: [&str; 24] = [
    "me", "it's me", "its me", "it is me", "still me", "it's still me", "that was me", "it was me", "me again", "just me", "it's just me", "yes it's me",
    "yeah it's me", "yes me", "私", "私です", "わたし", "わたしです", "僕", "僕です", "ぼくです", "自分", "自分です", "俺です",
];

/// Single words that are no one's name, said for "what?".
const NOT_NAMES: [&str; 12] = ["what", "sorry", "pardon", "huh", "hello", "hi", "hey", "um", "uh", "hmm", "who", "eh"];

/// What a turn heard as the answer to "who is speaking?" says, `profiles`
/// in hand, `in_use` the profile in use.
pub fn who_answer(heard: &str, profiles: &Profiles, in_use: Option<usize>) -> Who {
    let turn = without_please(&spaced(heard));
    let flat = squashed(heard);
    let is = |words: &[&str]| !turn.is_empty() && words.iter().any(|w| *w == turn || w.replace(' ', "") == flat);
    if is(&NOBODY) {
        return Who::Nobody;
    }
    let profile = |name: &str| profile_named(name, profiles).map(|i| if Some(i) == in_use { Who::Me } else { Who::Named(i) });
    // A name said as one ("it's Aki", "アキです"), so a profile named "Me"
    // is that profile.
    let named = |turn: &str, flat: &str| -> Option<Who> {
        for (before, after) in NAMING {
            if let Some(name) = name_between(turn, before, after) {
                return Some(profile(name).unwrap_or_else(|| unknown(name)));
            }
        }
        japanese_name(flat, &NAMING_JAPANESE).map(|name| profile(&name).unwrap_or(Who::Unknown(name)))
    };
    if is(&ME) {
        return named(&turn, &flat).filter(|w| matches!(w, Who::Named(_))).unwrap_or(Who::Me);
    }
    if let Some(found) = named(&turn, &flat) {
        return found;
    }
    // Yes or no before a name alone, so "No" isn't a profile named Noa.
    if let Some(yes) = super::answer(heard) {
        return if yes { Who::Yes } else { Who::No };
    }
    if let Some(found) = profile(&turn) {
        return found;
    }
    // "No, it's Sam": its last phrase.
    if let Some((_, last)) = phrases(heard).last().filter(|_| phrases(heard).len() > 1) {
        let (turn, flat) = (spaced(last), squashed(last));
        if is_me(&turn, &flat) {
            return Who::Me;
        }
        if let Some(found) = named(&turn, &flat).or_else(|| profile(&turn)) {
            return found;
        }
    }
    // A word alone, said as a name.
    let alone = !turn.is_empty() && !turn.contains(' ') && !heard.trim_end().ends_with(['?', '？']) && turn.chars().all(char::is_alphabetic);
    if alone && !NOT_NAMES.contains(&turn.as_str()) && !flat.chars().any(is_japanese) {
        return unknown(&turn);
    }
    Who::Unclear
}

fn is_me(turn: &str, squashed: &str) -> bool {
    !turn.is_empty() && ME.iter().any(|w| *w == turn || w.replace(' ', "") == squashed)
}

/// A name no profile has, as it's said back: each word's first letter a
/// capital.
fn unknown(name: &str) -> Who {
    let said = name
        .split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    Who::Unknown(said)
}

/// When Flow may ask who's speaking: not again for `ASK_AGAIN_AFTER`
/// after nobody answered; and, once told it's nobody (the TV), not about
/// a voice that's no profile's until voice mode next comes on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WhoAsks {
    others_quiet: bool,
    again_at: Option<Instant>,
}

impl WhoAsks {
    /// Whether to ask about a voice now, `known` where it sounds like a
    /// profile's.
    pub fn may_ask(&self, known: bool, now: Instant) -> bool {
        self.again_at.is_none_or(|at| now >= at) && (known || !self.others_quiet)
    }

    /// Nobody answered.
    pub fn unanswered(&mut self, now: Instant) {
        self.again_at = Some(now + ASK_AGAIN_AFTER);
    }

    /// Told it's nobody.
    pub fn nobody(&mut self) {
        self.others_quiet = true;
    }
}

/// Who spoke a message, for the assistant: a profile's name, and whether
/// the voice was weighed and matched it (Only my voice), or the profile
/// was only in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenBy {
    pub name: String,
    pub matched: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, print: Vec<f32>) -> Profile {
        Profile { name: name.into(), also: Vec::new(), model: VOICE_MODEL.into(), prints: vec![print], later: Vec::new(), keeps: ProfileVoice::default() }
    }

    fn three() -> Profiles {
        Profiles {
            active: Some("Sam".into()),
            profiles: vec![profile("Sam", vec![1.0, 0.0, 0.0]), Profile { also: vec!["アキ".into()], ..profile("Aki", vec![0.0, 1.0, 0.0]) }, profile("Robin", vec![0.0, 0.0, 1.0])],
        }
    }

    #[test]
    fn asking_to_switch_is_caught_whole_and_only_for_a_profiles_name() {
        let p = three();
        for (heard, to) in [
            ("This is Aki.", SwitchAsk::To(1)),
            ("It's Sam!", SwitchAsk::To(0)),
            ("Robin here.", SwitchAsk::To(2)),
            ("Switch to Aki's profile, please.", SwitchAsk::To(1)),
            ("switch to robyn", SwitchAsk::To(2)),
            ("アキです。", SwitchAsk::To(1)),
            ("アキさんに切り替えてください", SwitchAsk::To(1)),
            ("Switch profiles.", SwitchAsk::Anyone),
            ("プロフィールを切り替えて", SwitchAsk::Anyone),
        ] {
            assert_eq!(switch_asked(heard, &p), Some(to), "{heard}");
        }
        for heard in ["This is great.", "そうです", "This is Sam's code, can you fix it?", "Who's speaking?", "It's raining.", "switch to the other tab", "Sam"] {
            assert_eq!(switch_asked(heard, &p), None, "{heard}");
        }
        assert_eq!(switch_asked("This is Aki.", &Profiles::default()), None);
    }

    #[test]
    fn a_name_is_heard_loosely_as_whisper_spells_it() {
        let robin = profile("Robin", vec![1.0]);
        let heard = |name: &str, p: &Profile| name_apart(name, p).is_some();
        assert!(heard("robin", &robin) && heard("Robyn", &robin) && heard("RÓBIN", &robin));
        assert!(!heard("Ruben", &robin) && !heard("", &robin));
        let me = profile("Me", vec![1.0]);
        assert!(heard("me", &me) && !heard("we", &me));
        let long = profile("Alexandra", vec![1.0]);
        assert!(heard("Alexandria", &long) && heard("Aleksandra", &long));
        assert_eq!(letters_apart("kitten", "sitting"), 3);
    }

    #[test]
    fn the_phrase_counts_when_most_of_its_words_are_said() {
        let phrase = "Seven blue lanterns drift down the river.";
        assert!(said_phrase("seven blue lanterns drift down the river", phrase));
        assert!(said_phrase("Seven blue lanterns drifted down the river.", phrase));
        assert!(!said_phrase("And now the weather for the river valley.", phrase));
        assert!(said_phrase("七つの青い灯籠が川を流れる", "七つの青い灯籠が川を流れる。"));
        assert!(!said_phrase("anything", ""));
        for _ in 0..50 {
            assert!((1..=PHRASES).contains(&pick_phrase()));
        }
    }

    #[test]
    fn a_voice_is_taken_for_the_likest_profile_only_past_the_bar_and_ahead() {
        let p = three().profiles;
        assert_eq!(switch_to(&p, &[0.95, 0.2, 0.1], None, SWITCH_AT), Ok(0));
        assert_eq!(switch_to(&p, &[0.95, 0.2, 0.1], Some(0), SWITCH_AT), Ok(0));
        // Named Aki, but Sam's voice.
        assert_eq!(switch_to(&p, &[0.95, 0.2, 0.1], Some(1), SWITCH_AT), Err(NoMatch::Unlike));
        // Nobody's, or not enough anyone's.
        assert_eq!(switch_to(&p, &[0.5, 0.5, 0.5], None, SWITCH_AT), Err(NoMatch::Unlike));
        // Two alike.
        assert_eq!(switch_to(&p, &[0.7, 0.68, 0.0], None, 0.5), Err(NoMatch::CantTell { likest: 0, next: 1 }));
        // Reconfirming takes a lower bar.
        assert_eq!(switch_to(&p, &[0.5, 0.2, 0.0], Some(0), 0.4), Ok(0));
        assert_eq!(switch_to(&[], &[1.0], None, 0.4), Err(NoMatch::Unlike));
        assert_eq!(sounds_like(&p, &[0.1, 0.95, 0.1], Some(0)), Some(1));
        assert_eq!(sounds_like(&p, &[0.95, 0.1, 0.1], Some(0)), None);
        assert_eq!(sounds_like(&p, &[0.5, 0.5, 0.5], Some(0)), None);
    }

    #[test]
    fn a_new_voice_too_like_another_is_found() {
        let p = three().profiles;
        assert_eq!(alike_profile(&p, &[vec![0.98, 0.1, 0.0], vec![1.0, 0.05, 0.05]], None), Some(0));
        assert_eq!(alike_profile(&p, &[vec![0.98, 0.1, 0.0], vec![1.0, 0.05, 0.05]], Some(0)), None);
        assert_eq!(alike_profile(&p, &[], None), None);
        let apart = vec![profile("Sam", vec![1.0, 0.0, 0.0])];
        assert_eq!(alike_profile(&apart, &[vec![0.0, 1.0, 0.1], vec![0.1, 1.0, 0.0]], None), None);
    }

    #[test]
    fn who_is_speaking_is_answered_by_a_name_me_yes_or_no_or_nobody() {
        let p = three();
        let sam = p.in_use();
        for (heard, who) in [
            ("It's Aki.", Who::Named(1)),
            ("Aki.", Who::Named(1)),
            ("This is Robin speaking.", Who::Named(2)),
            ("アキです", Who::Named(1)),
            ("It's me.", Who::Me),
            ("Still me!", Who::Me),
            ("It's Sam.", Who::Me),
            ("私です", Who::Me),
            ("No, it's me.", Who::Me),
            ("No, it's Robin.", Who::Named(2)),
            ("Yes.", Who::Yes),
            ("Yeah, go ahead.", Who::Yes),
            ("No.", Who::No),
            ("Nobody.", Who::Nobody),
            ("That's the TV.", Who::Nobody),
            ("テレビ", Who::Nobody),
            ("Never mind.", Who::Nobody),
            ("I'm Jordan.", Who::Unknown("Jordan".into())),
            ("My name is Lee Ann.", Who::Unknown("Lee Ann".into())),
            ("Jordan.", Who::Unknown("Jordan".into())),
            ("ジョーダンです", Who::Unknown("ジョーダン".into())),
            ("What?", Who::Unclear),
            ("Sorry.", Who::Unclear),
            ("The weather is lovely today.", Who::Unclear),
        ] {
            assert_eq!(who_answer(heard, &p, sam), who, "{heard}");
        }
        // Yes and no before a name alone.
        let mut with_noa = p.clone();
        with_noa.profiles.push(profile("Noa", vec![0.5, 0.0, 0.5]));
        assert_eq!(who_answer("No.", &with_noa, sam), Who::No);
        assert_eq!(who_answer("Noa.", &with_noa, sam), Who::Named(3));
        // A profile named "Me" is that profile, where it isn't in use.
        let mut with_me = p.clone();
        with_me.profiles.push(profile("Me", vec![0.5, 0.5, 0.0]));
        assert_eq!(who_answer("It's me.", &with_me, sam), Who::Named(3));
        assert_eq!(who_answer("It's me.", &with_me, Some(3)), Who::Me);
    }

    #[test]
    fn flow_stops_asking_after_nobody_answers_and_about_strangers_once_told_its_the_tv() {
        let now = Instant::now();
        let mut asks = WhoAsks::default();
        assert!(asks.may_ask(false, now) && asks.may_ask(true, now));
        asks.unanswered(now);
        assert!(!asks.may_ask(false, now + Duration::from_secs(60)) && !asks.may_ask(true, now + Duration::from_secs(60)));
        assert!(asks.may_ask(false, now + ASK_AGAIN_AFTER));
        asks.nobody();
        assert!(!asks.may_ask(false, now + ASK_AGAIN_AFTER) && asks.may_ask(true, now + ASK_AGAIN_AFTER));
    }

    #[test]
    fn a_profile_worn_moves_its_own_settings_alone() {
        let mut config = VoiceConfig { english: "bm_george".into(), languages: "en".into(), send_after: 2.0, listen: "mine".into(), match_at: 50, ..VoiceConfig::default() };
        let mut p = three();
        p.profiles[1].keeps = ProfileVoice { japanese: "jm_kumo".into(), languages: "ja".into(), read_aloud: false, ..ProfileVoice::default() };
        p.wear(1, &mut config);
        assert_eq!(p.in_use_name(), Some("Aki"));
        // Sam's kept, Aki's on, the computer's own untouched.
        assert_eq!(p.profiles[0].keeps.english, "bm_george");
        assert_eq!(p.profiles[0].keeps.send_after, 2.0);
        assert_eq!((config.japanese.as_str(), config.languages.as_str(), config.read_aloud, config.english.as_str()), ("jm_kumo", "ja", false, ""));
        assert_eq!((config.listen.as_str(), config.match_at), ("mine", 50));
        // A change while Aki's in use is Aki's.
        config.send_after = 3.0;
        assert!(p.keep(&config));
        assert!(!p.keep(&config));
        assert_eq!(p.profiles[1].keeps.send_after, 3.0);
        p.wear(0, &mut config);
        assert_eq!((config.english.as_str(), config.send_after, config.read_aloud), ("bm_george", 2.0, true));
        // Every key a profile keeps is one of [voice]'s.
        let keys = serde_json::to_value(ProfileVoice::default()).unwrap();
        let mut named: Vec<String> = keys.as_object().unwrap().keys().map(|k| format!("voice.{k}")).collect();
        named.sort();
        let mut listed: Vec<String> = PROFILE_KEYS.iter().map(|k| k.to_string()).collect();
        listed.sort();
        assert_eq!(named, listed);
    }

    #[test]
    fn profiles_are_added_renamed_and_forgotten_by_names_of_their_own() {
        let config = VoiceConfig::default();
        let mut p = Profiles::default();
        assert_eq!(p.add("  ", vec![vec![1.0]], &config), Err(Refused::Empty));
        assert_eq!(p.add("Sam", vec![vec![1.0]], &config), Ok(0));
        assert_eq!(p.add("Aki, アキ", vec![vec![0.5]], &config), Ok(1));
        assert_eq!(p.in_use_name(), Some("Aki"));
        assert_eq!(p.profiles[1].also, ["アキ"]);
        assert_eq!(p.add("sam", vec![vec![1.0]], &config), Err(Refused::Taken));
        assert_eq!(p.add("Robin, アキ", vec![vec![1.0]], &config), Err(Refused::Taken));
        assert_eq!(p.add(&"x".repeat(NAME_MOST + 1), vec![vec![1.0]], &config), Err(Refused::TooLong));
        assert_eq!(p.rename(1, "Akiko"), Ok(()));
        assert_eq!(p.in_use_name(), Some("Akiko"));
        assert_eq!(p.rename(1, "Sam"), Err(Refused::Taken));
        assert_eq!(p.rename(0, "SAM"), Ok(()));
        assert!(p.forget(1).is_some());
        assert_eq!(p.in_use(), None);
        for n in 1..MOST_PROFILES {
            assert!(p.add(&format!("P{n}"), vec![vec![1.0]], &config).is_ok());
        }
        assert_eq!(p.add("One more", vec![vec![1.0]], &config), Err(Refused::TooMany));
    }

    #[test]
    fn a_reconfirmed_voice_is_adjusted_the_learned_four_always_kept() {
        let mut sam = Profile { prints: vec![vec![1.0, 0.0]; 4], ..profile("Sam", vec![]) };
        let before = sam.likeness(&[0.6, 0.8]);
        sam.adjust((0..LATER_KEPT + 3).map(|_| vec![0.6, 0.8]));
        assert_eq!((sam.prints.len(), sam.later.len()), (4, LATER_KEPT));
        assert!(sam.likeness(&[0.6, 0.8]) > before);
        // Another model's length, or a broken one, isn't taken.
        sam.adjust([vec![1.0], vec![f32::NAN, 0.0]]);
        assert_eq!(sam.later.len(), LATER_KEPT);
        let mut p = Profiles { active: None, profiles: vec![sam] };
        p.relearn(0, vec![vec![0.0, 1.0]]);
        assert!(p.profiles[0].later.is_empty());
    }

    #[test]
    fn profiles_are_kept_for_the_user_alone_and_the_voice_learned_before_becomes_the_first() {
        let folder = std::env::temp_dir().join(format!("flow-voice-profiles-{}", std::process::id()));
        let (path, old) = (folder.join("voice-profiles.json"), folder.join("voiceprint.json"));
        let config = VoiceConfig { english: "bf_emma".into(), ..VoiceConfig::default() };
        assert_eq!(read_profiles(&path, &old, "Me", &config), (Profiles::default(), false));
        super::super::keep_voiceprint(&old, &super::super::Voiceprint::new(vec![vec![0.6, 0.8], vec![0.8, 0.6]])).unwrap();
        let (first, migrated) = read_profiles(&path, &old, "Me", &config);
        assert!(migrated);
        assert_eq!(first.in_use_name(), Some("Me"));
        assert_eq!(first.profiles[0].prints.len(), 2);
        assert_eq!(first.profiles[0].keeps.english, "bf_emma");
        keep_profiles(&path, &first).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_eq!(read_profiles(&path, &old, "Me", &config), (first.clone(), false));
        // Another model's profile is left out, and the one in use with it.
        let mut other = first.clone();
        other.profiles[0].model = "another".into();
        keep_profiles(&path, &other).unwrap();
        assert_eq!(read_profiles(&path, &old, "Me", &config), (Profiles::default(), false));
        std::fs::remove_dir_all(&folder).ok();
    }
}
