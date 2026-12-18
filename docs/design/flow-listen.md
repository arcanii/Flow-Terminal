# Flow-Listen: speech to text for Flow's assistant, and subtitles

Planned with the user on the PC, and agreed by them, 2026-12-18.
Nothing is built yet. Flow's BACKLOG.md, "Hearing: speech to text", holds
the ask (2026-11-27), and "Voices: a `say` app" the app that answers
aloud, flow-say (arcanii/Flow-Say, its DESIGN.md). This doc is the design
as agreed, to be kept up to date as it's built. It's here in Flow as
`docs/design/flow-listen.md` until Flow-Listen's repository is made, and
then moves there, beside what it designs, as flow-say's did (Flow's
`docs/design/say.md` until 2026-11-17); Flow's own part, voice mode,
stays here as `docs/design/voice-mode.md`. Where it names a file or a
function of Flow's or Flow-Say's, it says so; the names of Flow's that
don't exist yet are proposals.

## Context

Flow's assistant reads what the user types and answers on screen.
flow-say (0.1.4) can already speak, in Kokoro's voices through ONNX
Runtime, but only when the assistant runs it. The ask: Flow hears the
user, so a request can be said rather than typed, and the assistant can
hold a spoken conversation, listening through a new app, `flow-listen`,
and answering aloud through flow-say. And `flow-listen` turns a video's
speech into subtitles.

What was learned before (FilmCraft, 2026-11, on this PC):
- **faster-whisper worked.** FilmCraft's Windows build couldn't
  transcribe, so a clip was transcribed outside it with faster-whisper
  1.2.1 (CTranslate2, int8 on the CPU) in a Python 3.12 venv: Whisper
  `small` did a 74-second phone clip in 11 s. Flow-Connectors' subtitle
  skill (`connectors/filmcraft/skills/subtitle/`, `fc_transcribe.py`)
  still does it that way, with about 1 GB of Python and model.
- **Python was the trouble.** PyAV's older releases had no wheels for
  Python 3.12 on Windows, so the script decodes the sound itself. A
  program of Flow's own, with nothing to set up, is what's wanted.
- **Language detection guessed wrong** on a short clip: a few words of
  Japanese came out as Korean. The skill asks the user the language
  first.
- **Whisper mishears names, brands and codes** ("AB12" came out as "AB
  12"), so the user corrects the subtitles before they're used.
- **Pure Rust was slow.** FilmCraft's own Whisper on candle, on the CPU,
  took about 9.5 minutes for 797 words with `tiny` on an Apple silicon
  laptop (12.2% word error rate). It's off in FilmCraft's releases.
- **An iPhone .mov** carries a second, 5-channel sound stream that
  FilmCraft couldn't read. The first stream that can be read is the one.

## The user's choices (2026-12-18)

- **Where it lives:** its own private repository, arcanii/Flow-Listen,
  with its own version and its own catalog entry, `flow-listen`, built as
  Flow-Say is. It copies the code it shares with Flow-Say (fetching,
  finding its folders) rather than sharing a crate.
- **The engine:** whisper.cpp, built from a pinned tag, as Flow-Say
  builds espeak-ng. One engine does both the conversation and the
  subtitles.
- **The model:** Whisper large-v3-turbo (574 MB, 5-bit) for both, the
  best Japanese of the choices, fetched the first time it's needed, on
  the user's yes. Measured on each system before release (below).
- **How the assistant hears:** a voice mode of Flow's panel, in a Flow
  release after this app is out. Flow runs `flow-listen` and `flow-say`
  itself; what the user says becomes their message, shown in the panel,
  and the reply is read aloud. Dictation into the panel's input comes
  with it.
- **Sending:** hands-free. When the user stops speaking, the words show
  in the input and go as their message after a short pause (1.5 s), unless
  a key or a click keeps them there to correct.
- **Approving by voice:** a spoken yes answers a waiting card. For a
  high-risk one, Flow asks twice, in the user's words: "This is high
  risk, are you sure?", then "Are you really sure?", and only two yeses
  run it.
- **Read aloud:** the reply's words, without its code. Flow asks the
  assistant for short spoken answers and reads the reply's text, leaving
  out code blocks, commands, paths and links, which stay on screen.
- **The microphone closes by itself** when Flow is put away or
  minimized, when the screen locks, and after 2 minutes with nobody
  speaking (a setting). It's never open while Flow speaks or the
  assistant works.
- **Subtitles in the first version:** `flow-listen subtitles clip.mov`
  writes `.srt` and `.vtt`. Translating into English goes to the
  backlog (large-v3-turbo wasn't trained to translate).
- **A video's sound:** read by Symphonia, built in, for the usual files;
  through ffmpeg, where it's installed, for the rest.

## What it does

One program, `flow-listen` (no shorter name: nothing on the Mac needs
standing in for, as flow-say's `say` does).

```
flow-listen                          listen once, print what was said, end
flow-listen --from talk.wav          the same from a WAV, not the microphone
flow-listen subtitles <file>...      a video's or a recording's subtitles
flow-listen --serve                  for Flow: listening on its word, JSON lines (below)
flow-listen --devices                the microphones, the default marked
flow-listen --setup                  fetch the model now (asks first)
flow-listen --ready                  exit 0 if the model is there, 1 if not
flow-listen --hello                  flowapp's introduction after an install
flow-listen --version, --help
```

- `--language <code>` holds it to one language (`ja`, `en`, any of
  Whisper's). `--languages en,ja` lets it choose among those: whisper.cpp
  gives a probability for every language it knows
  (`whisper_lang_auto_detect`), and the most likely of the ones named is
  used, so Japanese is never heard as Korean. The default is `auto`
  among all of them in a terminal; Flow passes the user's languages.
- `--device <name>` picks a microphone, `--pause <seconds>` the silence
  that ends a turn (0.7).
- Listening once in a terminal shows a level meter on its line while
  it listens, and prints the words alone on stdout, so `$(flow-listen)`
  works in a script.
- `--from` is how the tests, and anyone checking it without speaking,
  feed it sound. A WAV made by `flow-say -o` is the usual one.
- What it hears is kept in memory only, never written to disk or sent
  anywhere, and dropped once it's text.

## The engine and its models

**whisper.cpp** (ggml-org/whisper.cpp, MIT), C and C++, built by the
release scripts from a pinned tag: v1.9.6 (2026-11-23) is the newest
today; the newest at least two weeks old when it's built is taken, as
Flow-Say takes its crates. Why it, over the other two weighed:
- Whisper on ONNX Runtime would reuse the runtime Flow-Say already
  ships, but Whisper's decoding (the mel, the tokenizer, the decoder's
  loop with its cache, timestamps) would be written from scratch, and
  the Mac would run on the CPU unless CoreML were added.
- Moonshine's streaming models (MIT, on ONNX Runtime; 58M parameters for
  Japanese) answer sooner, but come one model per language, so the
  language must be known first, and subtitles would still want Whisper:
  two engines to ship.
- whisper.cpp runs Whisper on the Mac's GPU through Metal, on the CPU
  elsewhere, carries Silero's voice activity detection in the same
  library (in ggml's form), and gives words' times (DTW on the alignment
  heads, `dtw_aheads_preset` for large-v3-turbo) for subtitles.

**Its binding** is Flow-Listen's own: `src/whisper/ffi.rs`, the few
dozen functions of the pinned `whisper.h` written out by hand (as Flow
writes Carbon's), the library linked statically from what
`scripts/build-whisper.sh` (and `.ps1`) built into `target/`. whisper-rs
(0.16.0, 2026-03-12, Unlicense) was weighed: it builds a whisper.cpp of
its own choosing through its `-sys` crate, which lags the tag Flow-Listen
would pin, and gives less say over the build's flags.

**The build's flags:** static (`BUILD_SHARED_LIBS=OFF`), no examples or
tests, no OpenMP (ggml's own threads, so Linux needs no libgomp), not
`GGML_NATIVE`. The Mac: Metal with its shaders built into the program
(`GGML_METAL_EMBED_LIBRARY`) and Accelerate. x86-64: it must run on
whatever CPU a Flow user has, so either ggml's variants for each kind of
CPU (`GGML_CPU_ALL_VARIANTS` with `GGML_BACKEND_DL`, the variants as
libraries in `lib/`, loaded with `ggml_backend_load_all_from_path` from
the version's folder, as flow-say finds its `lib/`), or one build for
AVX2 and a line in the requirements. Which is settled when it's built,
by trying both. Windows: MSVC with the C runtime linked statically
(`/MT`), so no Visual C++ DLLs go with it. Linux: zig's cc and c++
against glibc 2.31, as Flow-Say's espeak-ng. No GPU on Windows or Linux
in the first version (Vulkan is in the backlog).

**The models,** fetched from Hugging Face's `ggerganov/whisper.cpp` (and
`ggml-org/whisper-vad`) at a pinned revision, each file's size and
SHA-256 a constant in the program, as flow-say pins Kokoro's:

| File | Size | For |
| --- | --- | --- |
| `ggml-large-v3-turbo-q5_0.bin` | 574 MB (547 MiB) | everything |
| Silero VAD in ggml's form | under 1 MB | when someone speaks |
| `ggml-small-q8_0.bin` | 264 MB | only where the user picks it in Settings |

- Whisper's weights are OpenAI's, MIT. Silero VAD is MIT from its 6.x
  releases on, but PyPI showed 6.0.0 as CC BY-NC: the pinned version's
  own LICENSE is read before it's pinned. Neither is carried, so the
  notices only name them.
- large-v3-turbo is large-v3 with 4 decoder layers in place of 32: its
  encoder is still large-v3's, which costs the most for a short turn.
  For a turn of a few seconds, whisper.cpp's `audio_ctx` lets the encoder
  look at only as much of its 30-second window as the turn fills, which
  cuts that cost; whether turbo stays accurate so is one of the things
  measured.
- Whisper writes things nobody said where there's only noise ("Thank
  you.", 「ご視聴ありがとうございました」). So only what the voice
  activity detection calls speech is transcribed, a segment whose
  no-speech probability is high is dropped, non-speech tokens are
  suppressed, and a turn that's nothing but one of a short list of those
  phrases, said quietly or briefly, is dropped too.

**Measured before release** on each system (the Mac's M-series with
Metal, this PC's CPU, the Linux box): a 5-second turn, from the end of
speech to its text; and the 74-second FilmCraft clip, whose 11 s with
faster-whisper `small` is the mark to compare with. If a turn on a CPU
takes more than about 2 s, the user is asked again about the default
there (small for talk is the fallback). Settings and `--model` choose
either model whatever the default.

## The microphone

Recording comes to Flow-SDK's `audio` feature, beside its output, as
`audio::Input` in a new tag (v0.1.5), so it lives where the SDK's sound
already lives and any program on the SDK can use it:
- **The Mac and Windows:** cpal's input stream (the SDK's cpal 0.18),
  the default microphone or the one named, whatever its format, made mono
  and resampled to 16 kHz.
- **Linux:** ALSA's library loaded as it runs, as the SDK's output loads
  it (`alsa.rs`): `snd_pcm_open` of `default` for capture, 16 kHz mono
  16-bit, which ALSA's plug layer converts and passes to PipeWire or
  PulseAudio. No headers are needed to build.

What each system asks:
- **The Mac** asks the user once, naming the app responsible for the
  program, which in a Flow tab, or run by Flow itself, is Flow. Flow.app
  already carries `NSMicrophoneUsageDescription` ("A program running in
  Flow wants to use the microphone.", and in Japanese) and the hardened
  runtime's `com.apple.security.device.audio-input` entitlement
  (`macos/packaging/`), so today's Flow lets it ask. flow-listen is signed
  with the entitlement too; which signature macOS checks is tried on the
  Mac. A no is remembered by macOS: flow-listen says where to change it
  (System Settings → Privacy & Security → Microphone).
- **Windows** asks nothing of a desktop program, but its privacy setting
  "Let desktop apps access your microphone" may be off, which leaves the
  stream silent. Two seconds of exact zeros are taken for that, and
  flow-listen names the setting.
- **Linux** asks nothing.

The microphone is open only while flow-listen is listening, and closed
between turns, so the system's own sign (the Mac's orange dot, Windows'
microphone in the taskbar) always tells the truth.

## Knowing when the user has stopped

Silero's voice activity detection, through whisper.cpp's own
(`whisper_vad_*`), reads the sound as it comes, a probability of speech
for each 32 ms:
- **Speech begins** after 250 ms that are speech, so a cough or a door
  isn't a turn.
- **The turn ends** after `--pause` (0.7 s) that aren't. Then it's
  transcribed. The 1.5 s Flow waits before sending (below) is on top of
  this, so the user who pauses to think and goes on adds to the same
  message.
- **A long turn** is cut at a pause once it nears Whisper's 30-second
  window, or at 30 s, transcribed, and listening goes on; the pieces join.
- **Nobody speaking** for `voice.idle` (2 minutes) ends voice mode.

It doesn't listen while flow-say speaks (Flow holds it), so it never
hears its own replies, and needs no echo cancellation. Interrupting a
reply by speaking ("barge-in") needs that, and is in the backlog; Esc
stops the speech.

## Serving Flow: `--serve`

Flow runs `flow-listen --serve` as a child of its own, not in a tab, and
keeps it while voice mode is on, so the model stays loaded between turns.
They talk in JSON lines, a line at most 64 KiB:

From Flow, on its stdin:
- `{"listen": {"languages": ["en", "ja"], "pause": 0.7, "for": "turn"}}`:
  open the microphone and listen for one turn (`"answer"` for a card's
  yes or no, which is short and needs no long wait).
- `{"hold": true}`: close the microphone and drop what was being heard.
- `{"fetch": true}`: fetch the model (only after the user's yes).
- stdin closing ends it.

From flow-listen, on its stdout:
- `{"ready": {"model": "large-v3-turbo", "device": "…", "gpu": "Metal"}}`,
  or `{"missing": {"bytes": 574000000}}` where the model isn't there yet;
  then `{"fetching": {"done": n, "of": m}}`.
- `{"open": true}`, `{"closed": true}`: the microphone.
- `{"level": 0.27}`, about ten a second while it's open, for the meter.
- `{"speech": true}` and `{"speech": false}`: someone started and
  stopped.
- `{"heard": {"text": "…", "language": "ja", "seconds": 3.1, "took": 0.6}}`.
- `{"error": {"kind": "microphone-refused" | "microphone-silent" |
  "no-microphone" | "model" | …, "detail": "…"}}`: Flow says each kind
  in the user's words; the detail is for the log.

Flow runs only the copy flowapp installed (`apps::bin_dir()`, its
version checked in `installed.json`), never a `flow-listen` found on the
PATH, so a program of the same name elsewhere can't stand in for it; the
same for `flow-say`. Flow takes the text as the user would type it:
control characters out (`shell::without_keys`), at most the input's
`Input::MOST`.

## In Flow: voice mode

A Flow release after flow-listen 0.1.0 (0.1.52 or later). Its design
goes to Flow's own `docs/design/voice-mode.md` when it's built; here is
what's agreed.

**Turning it on:** the panel's microphone button beside Attach
(`Hit::Talk`), `/talk`, the palette, and a key of its own
(`Command::VoiceMode`, none at first, set in Settings' Keys). Esc, the
button or the key again ends it. While it's on, a pill in the title bar
says so (`View::listening`, in `BAD` red while the microphone is open,
dim while it's closed), which a click ends; screen readers get it as a
toggle. The first time, Flow asks for the model's 574 MB from Hugging
Face, and runs the fetch on the user's yes, with its progress in the
panel.

**Dictation:** a key held (`Command::Dictate`, none at first) listens
while it's held and puts the words at the input's caret; `/dictate`
listens for one turn. Dictation never sends.

**A turn:** Flow listens; the words show in the input as they're heard,
with a mark that they were spoken; 1.5 s later (`voice.send_after`; off
means wait for Enter) they go through `send_to_assistant` as the user's
message. A key or a click in the input before then keeps them there,
for the user to correct and send. Speaking again adds to them. The
microphone closes as the message goes and stays closed while the
assistant works.

**The reply read aloud:** each finished piece of the reply's text (a
piece ends where a tool call comes, or the turn ends) is read by
`flow-say -f -`, its text on stdin. Read is its prose, list items and
headings; left out are fenced blocks, inline code, tables, links'
addresses (their words stay), and paths, which stay on screen. A reply
mostly in Japanese (kana or kanji) is read in a Japanese voice
(`voice.japanese`, `jf_alpha`) where the person's own voice is English,
since a Kokoro voice speaks its own language alone. When flow-say isn't
installed, replies stay on screen and a toast says how to hear them.
When the reading ends, Flow listens again.

**What the assistant is told** (`VOICE_PROMPT`, added to the system
prompt while voice mode is on): the user is speaking and listening;
their messages are Whisper's text and may be misheard, names, numbers
and codes most of all, so ask when such a word matters; answer in a few
short sentences of plain speech; put any command or code in a fenced
block, which is shown and not read; don't run flow-say yourself, Flow
reads your replies. flow-say's skill ("don't speak your replies") stays
as it is.

**Approving by voice:** while a card waits, Flow reads it and listens
for the answer:
- A command card: its explanation, then "May I run it?". An MCP
  server's tool: "May I use {tool} from {server}?". The words are Flow's
  own (`voice.*` in both locales), so the model can't word them away.
- The answer is the whole turn, nothing else, matched in English and
  Japanese whatever the interface's language: yes, yeah, sure, okay, go
  ahead, run it, do it, はい, ええ, お願いします, どうぞ, 実行して; no,
  nope, skip, stop, cancel, いいえ, いや, やめて, キャンセル. "Yes, and
  then delete the rest" is no answer.
- **High risk is asked twice,** as the user asked: a command rated high
  (`command_risk`, what `always_asks`, `needs_admin` or `restarts` say,
  a program Flow can't read), a plan to work on its own (Let it work),
  and anything asked while working on its own. Flow says "This is high
  risk: {why}. Are you sure?", and after a yes, "Are you really sure?".
  Each yes is a turn of its own, heard after its question was read in
  full; "yes, yes" in one turn is one.
- Anything else, or nothing for 20 s, and Flow says once "Please say
  yes or no, or use the card"; then it leaves the card to the keys and
  says so. A no skips, as Skip does. Keys and clicks work all the while.
- The card says it was answered by voice (`card.voice_yes`, "twice"
  for high risk), and the journal's step too.
- Never by voice: a server's form or link (`AskCard`), an outside app's
  card (`McpAsk`, another app's request, not this conversation), a
  password a command waits for, and Settings.

**When it stops listening on its own:** Flow put away or minimized, the
screen locked (a new `Platform` event: the Mac's
`com.apple.screenIsLocked`, Windows' session notification, Linux's
logind `LockedHint`), 2 minutes with nobody speaking (`voice.idle`), and
any error from the microphone. Each says so in a toast, and the pill
goes.

**Not at all:** in an elevated Flow (an administrator's microphone and
approvals), a guest Flow (the `flow` command's), snapshots and
recordings, which show it made up (`voice.png`, `voice-approve.png`)
and hear nothing.

**The journal and history:** a spoken message is kept as a typed one
is (the panel's `sent`, the journal's steps), with what
`history::looks_secret` flags left out.

**Settings** (a Voice section, after the Assistant's): voice mode's key
and dictation's (in Keys), send after (1.5 s, or wait for Enter),
approve by voice (on), stop after (2 minutes), languages heard (the
interface's and the system's, from `Platform::languages`), the model
(large-v3-turbo, or small), the microphone (`flow-listen --devices`),
read replies aloud (on), and the Japanese voice. `flow-settings` sees
none of it: a program in a tab must not turn the user's microphone on
or approving by voice off.

**Words:** every string in `core/locales/en.json` and `ja.json`; help's
page (`Page::Voice`) and the manual's `docs/manual/voice.md`; the
README's Why Flow where it's worth saying.

**What it leaves** (for Flow's `docs/design/untrusted-output.md`): a
voice in the room (a video, a call) is taken as the user's. What's
heard shows before it goes, cards are read aloud before a yes counts,
and high risk needs two. Headphones keep flow-say's voice and others
out of the microphone.

## Subtitles

```
flow-listen subtitles clip.mov                 clip.srt and clip.vtt beside it
flow-listen subtitles clip.mov --language ja   clip.ja.srt and clip.ja.vtt
flow-listen subtitles *.mp4 --format srt --out subs/
flow-listen subtitles clip.mov --words         clip.words.json too
```

**Reading the sound:** the first sound stream that can be decoded (or
`--track n`), made mono and resampled to 16 kHz.
- **Symphonia** (pure Rust, MPL-2.0), built in: MP4, MOV and M4A, MKV and
  WebM, Ogg, WAV, MP3, FLAC, with AAC, MP3, FLAC, ALAC, Vorbis or PCM.
  Nothing to install.
- **ffmpeg,** where it's on the PATH, for the rest (Opus in WebM, AC-3,
  and whatever else Symphonia can't read): `ffmpeg -nostdin -i
  file:<path> -map 0:a:<n> -ac 1 -ar 16000 -f f32le -`, the `file:`
  making a name that starts with `-` or looks like an address only a
  file's. Where it isn't there, flow-listen says which stream it
  couldn't read and that ffmpeg would. It never fetches ffmpeg.

**Transcribing:** the whole file through whisper.cpp with its voice
activity detection on, words' times from DTW, the language as given or
chosen among `--languages` (and said, since on a short clip a guess can
be wrong). A line on the terminal shows how far it's got, and after the
first minute an estimate of the rest. On a CPU, turbo may take as long
as the video or longer; that's measured, and said in the manual. The
whole file's sound is held at once (an hour is 230 MB); past four hours
it's refused, and taking it in pieces is in the backlog.

**Laying out the captions** (`src/captions.rs`), from the words and
their times:
- **Latin letters:** at most 42 characters a line and two lines, at
  most 7 s and at least 5/6 s on screen, a gap of at least 83 ms (two
  frames at 24 fps) between, as Netflix's English guide has them; cut at
  a sentence's end first, then at a clause's mark, then between words,
  never inside one.
- **Japanese** (and Chinese): at most 13 full-width characters a line
  and two lines, cut at 。 then 、 then between Whisper's tokens, as
  Netflix's Japanese guide has them (checked against it when built).
- `--line` and `--lines` change them.

**Writing them:**
- **SRT:** numbered cues, `00:01:02,345 --> 00:01:04,000`, CRLF line
  ends as SubRip wrote them, UTF-8 without a BOM.
- **WebVTT:** `WEBVTT`, then cues with `.` before the milliseconds; `&`,
  `<` and `>` written as entities, and `-->` never left in a cue's text.
- `--words`: every word with its start and end in seconds, as JSON, which
  FilmCraft's `transcript.set` takes once it's put in ticks. With it, the
  FilmCraft subtitle skill can run `flow-listen` in place of
  faster-whisper's 1 GB.
- A file already there isn't written over: flow-listen says so, and
  `--overwrite` writes over it.

The download's skill (`skills/subtitles/SKILL.md`, off until turned on
in Flow's Settings → Skills, as every package's is) tells the assistant
how to make them: ask the user the language first, say the 574 MB before
the first fetch, run `flow-listen subtitles`, show the `.srt` and ask
for corrections, since Whisper mishears names and codes.

## Its files

**The download** (`apps/flow-listen/<version>/`):

```
bin/flow-listen                      the program (whisper.cpp inside it)
lib/                                 ggml's per-CPU libraries, if that's how x86-64 is built
share/man/man1/flow-listen.1         the page
skills/subtitles/SKILL.md            the skill, off until turned on
flowapp.json                         {"hello": ["flow-listen", "--hello"]}
LICENSE-MIT, LICENSE-APACHE, THIRD-PARTY-NOTICES.txt
```

**Fetched on first use** (`apps/flow-listen/models/`), beside the
versions so an upgrade keeps them and `flowapp remove flow-listen` takes
them: the files in the table above, each into `.part`, its size and
SHA-256 checked, renamed into place, picked up again with a range,
redirects followed only to `huggingface.co` and `*.hf.co` over https, as
flow-say's `fetch.rs` does for GitHub. Nothing is fetched without a yes:
in a terminal it asks, and Flow asks in its panel.

**Finding them:** as flow-say's `place.rs`: beside its own path, else
flowapp's folder at `installed.json`'s version; `FLOW_LISTEN_HOME`
names another, for the tests and a build being tried.

## Building and releasing

As Flow-Say's downloads are made, one tarball per system and chip, made
on that system: the Mac (Apple silicon, macOS 14 or later), Windows
(x64) and Linux (x86-64, glibc 2.31).
- `scripts/build-whisper.sh` and `.ps1` fetch whisper.cpp's tag
  (SHA-256 pinned in `third_party/whisper.cpp/README.md`) and build it
  with the flags above.
- `scripts/app-release.sh` (Mac), `app-release-linux.sh` and
  `app-release.ps1`: build, write the page and the notices (whisper.cpp's
  and ggml's MIT, then Flow's `third_party_notices --manifest-path` for
  the crates, Symphonia's MPL-2.0 among them), pack, unpack and try:
  `--version`, `--devices`, a WAV made by flow-say transcribed (with the
  model from `target/home`), a short MP4 subtitled, no build folder named
  in any file, and on Linux the glibc each part needs. The Mac's signs
  with the Developer ID and the audio-input entitlement, and with
  `--notarize` has Apple notarize it. Then the tarball is signed with
  Flow's key and `app_catalog` writes the entry. `--unsigned` stops once
  it's made and tried.
- `CARGO_ENCODED_RUSTFLAGS` remaps the home folder and the repository,
  as every release script of Flow's does.
- Its catalog summary: "Flow-Listen: hears you for Flow's assistant, and
  writes a video's subtitles, on this computer; Whisper's model (574 MB)
  is fetched the first time it's needed."
- Never signed, published or pushed without the user's word: publishing
  the catalog offers the app to every Flow.

## Tests

- **Without the model:** the flags; the JSON lines both ways, a line too
  long refused; the turn's start and end from made-up probabilities;
  choosing a language among those allowed from made-up probabilities;
  dropping Whisper's phrases for silence; captions laid out in English
  and Japanese (lengths, lines, durations, gaps, cuts); SRT and WebVTT
  written and escaped; Symphonia reading small files the tests make;
  ffmpeg's arguments; fetching from a local server (a good file, a wrong
  size, a wrong SHA-256, a `.part` picked up, a redirect elsewhere
  refused); finding its folders.
- **With the model,** behind `FLOW_LISTEN_MODEL`: flow-say's WAVs heard
  back. `flow-say -o` makes sentences in English and Japanese, flow-listen
  `--from` writes them, and the words must come back with a small error
  rate. No human voice is needed, so it runs on each system.
- **By hand:** the microphone on each system, the user speaking
  (the agent can't); the Mac's question; Windows' privacy setting off; a
  video subtitled and played with its `.srt`.
- **In Flow:** what's read aloud from a reply's markdown; the answers
  matched; the double yes; the pill and the readers' toggle; snapshots.

## The first version, and what's left

**flow-listen 0.1.0:** listening once, `--from`, `--serve`, `--devices`,
`--setup`, `--ready`, `--hello`, subtitles (SRT, WebVTT, `--words`),
large-v3-turbo with small as a choice, for the Mac, Windows and Linux,
with the skill. **Flow-SDK v0.1.5:** `audio::Input`. **Flow 0.1.52 or
later:** voice mode, dictation, approving by voice with high risk asked
twice, its settings, help, manual and snapshots.

**To the backlog** (Flow-Listen's own, and Flow's "Hearing"):
- **Translating subtitles into English:** Whisper's translate task, which
  large-v3-turbo wasn't trained for; Whisper medium (539 MB, 5-bit) does
  it, fetched for `--translate`.
- **Interrupting a reply by speaking:** echo cancellation (WebRTC's AEC3,
  or speexdsp's), so the microphone can stay open while flow-say speaks.
- **Words while speaking:** whisper.cpp run again over the growing turn
  each second, or Moonshine's streaming models (MIT, Japanese among
  them) for the live part.
- **The GPU on Windows and Linux:** whisper.cpp's Vulkan, then CUDA.
- **Reading replies as they come:** flow-say staying loaded and
  speaking each sentence as it's written (Flow-Say's own backlog has a
  `say` that stays loaded).
- **Words to expect:** names from flow-say's `people.json` and a
  project's own words given to Whisper as its prompt.
- **Subtitles:** speakers labelled, long videos in pieces, subtitles in
  the picture (FilmCraft does that), a Japanese model of its own
  (kotoba-whisper).
- **Dictating into a pane,** typed at the shell's prompt as the drop
  types a path.
- **OpenAI's transcription** with the OpenAI key, for a computer too slow
  for Whisper, which sends the sound away and so is the user's choice.
- **Linux on arm64 and the Mac on Intel.**

Left out on purpose: a wake word ("Hey Flow"), which would mean a
microphone always open.

## Settled with the design

The user chose each of the choices above. These were proposed in the
design, not asked one by one, and were agreed with the rest of it on
2026-12-18:
- **Recording in Flow-SDK** (`audio::Input`, a v0.1.5 tag) rather than
  in Flow-Listen alone. Flow-Say moves to the same tag with it.
- **The binding written by hand** over the pinned `whisper.h`, not
  whisper-rs.
- **The names:** `flow-listen`, `/talk`, `/dictate`, the Voice section,
  and no default keys for voice mode and dictation until they're tried.
- **The waits:** 0.7 s of silence ends a turn, 1.5 s more sends it,
  20 s for a card's answer, 2 minutes with nobody speaking ends voice
  mode.
