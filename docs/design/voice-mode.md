# Voice mode: talking with the assistant

Agreed with the user on 2026-12-18 as part of flow-listen's design
(Flow-Listen's `DESIGN.md`, "In Flow: voice mode"; Flow's copy as it was
then is `docs/design/flow-listen.md`), and written here, naming Flow's own
types and files, on 2026-12-19, as it's built, for a Flow release after
0.1.51. Its open points were settled with the user on 2026-12-19:
dictation built with it, the Mac's screen lock now and the others'
later, closing the panel ending voice mode, kept or typed words holding
the microphone, cards by keys alone without flow-say, and the voice
strip. The assistant's panel hears the user through flow-listen
(arcanii/Flow-Listen, speech to text with whisper.cpp and Whisper
large-v3-turbo) and reads its replies aloud through flow-say
(arcanii/Flow-Say, Kokoro's voices). Both are flowapp's apps, which Flow
runs itself: flow-listen as a child it keeps while voice mode is on,
flow-say once for each piece it reads.

Why Flow and not a skill: the model acts only in its turns, while
listening, sending and reading aloud run around them, and an approval by
voice has to be Flow's own words, which the model can't word away. The
skills stay for what they do: flow-say's for speaking text on request,
flow-listen's for `flow-listen subtitles`.

## Turning it on and off

- **On:** the panel's **Talk** button, beside Attach at the input's right
  end (`Hit::Talk`, `ui::draw_input`), `/talk`, the palette, and
  `Command::VoiceMode` (`keys::TABLE`'s `voice_mode`, no key at first, set
  in Settings' Keys). Turning it on opens the panel.
- **Off:** the button, `/talk`, the key or the pill again; Esc when
  nothing else in the panel takes it (below); closing the panel; and the
  stops of their own (below). Each stop the user didn't make says why in a
  toast.
- **The title bar's pill** (`View::listening`, beside on-top): `🎙 voice`
  dim while voice mode is on with the microphone closed, `🎙 listening`
  lit in `BAD` red while it's open, `🔊 speaking` lit while Flow reads. A
  click ends voice mode (`Hit::StopVoice`). Readers get it as a toggle
  (`access::Button::toggle`), as on-top's.
- **Never** in an elevated Flow (`Platform::elevated`: an administrator's
  microphone and approvals), a guest Flow (the `flow` command's
  `as_guest`), snapshots or recordings: there it says so in a toast and
  stays off. Snapshots show it made up (below).
- **flow-listen not installed:** the panel says so with the command,
  `flowapp install flow-listen`, in a span of its own (its Copy), and
  voice mode stays off. **flow-say not installed:** voice mode runs, the
  replies stay on screen, cards are answered with the keys alone (nothing
  heard counts for a card no one read out), and a toast says
  `flowapp install flow-say` hears them.
- **Which copies:** only what flowapp installed: `apps::bin_dir()`'s
  `flow-listen` and `flow-say`, each run only where `installed.json`
  (`apps::Installed`) lists its app, never one found on the PATH, so a
  program of the same name elsewhere can't stand in for it.

## flow-listen, Flow's child

`core/src/voice.rs` holds what Flow and flow-listen say to each other and
everything that decides without a window (tested alone);
`core/src/app/voice.rs` is the window's side (`App::voice`, a
`Option<VoiceMode>`).

- **Started** as voice mode goes on: `flow-listen --serve`, with `--model
  small` where Settings chose it, its standard input a pipe Flow writes,
  standard output read a line at a time on a `flow-voice` thread into
  `UserEvent::Voice(voice::Told)`, standard error to the log. No tab and
  no shell: it's Flow's child, as an MCP server's program is
  (`mcp::client`'s stdio). Voice mode ending closes its standard input,
  which ends it; it's killed if it hasn't ended a second later. On
  Windows it, flow-say and `--devices` start with no window of their own
  (`voice::command`, `CREATE_NO_WINDOW`): a release Flow has no console
  to lend them, so Windows would open one for each, a black window as
  voice mode came on and one for each piece read, as Flow's MCP client
  already knew (2026-12-20).
- **What Flow says** (`voice::Ask`, a JSON line each, at most 64 KiB):
  `{"listen": {"languages": [...], "for": "turn" | "answer", "device":
  "…", "voices": true}}`, `{"hold": true}`, `{"fetch": true}`, and
  `{"fetch": "voices"}` for the voice model (Only my voice, below).
- **What it hears back** (`voice::Told`): `ready` (with `plays` and
  `voices`), `missing` (the bytes to fetch), `fetching` (done and of),
  `voices` (the voice model fetched and loaded), `open` and `closed` (the
  microphone), `level` (about ten a second, for the meter), `speech` true
  and false, `voice` (a turn's first voiceprint, where asked), `heard`
  (text, language, seconds, and its `voice` where asked), and `error`
  with its kind. A
  line that doesn't read, or past 64 KiB, goes to the log and is passed
  over.
- **What's heard** is taken as typed text: control characters out
  (`shell::without_keys`), at most `Input::MOST` characters.
- **The model, the first time:** `missing` puts a question in the panel's
  voice strip (below), "Voice mode needs Whisper's model, 574 MB from
  Hugging Face", with **Fetch** and **Not now** (`Hit::VoiceFetch`,
  `Hit::VoiceNotNow`; Enter in an empty input fetches, Esc is Not now,
  which ends voice mode). Fetch sends `{"fetch": true}`; the strip shows
  `fetching`'s progress; `ready` starts the listening.

## A turn

- **Listening** goes on from Talk until it's turned off (`voice::wants`:
  asked for by the user on 2026-12-19, "once the talk has been pressed,
  the mic should always be listening until the user turns off talk"),
  whatever else is going on: the assistant at work, Flow reading, a card
  waiting, words kept, Settings or anything else in front. The first
  version closed it for each, which the user found left them unheard, and
  which switched Bluetooth headphones' sound at every turn (below). What's
  heard then goes where it may, decided as it's heard: while the
  assistant works, into the input, sent once it's done
  (`voice.strip.listening_working`); while Flow reads, as Speaking over a
  reply says; while something voice must never answer is in front
  (Settings, an outside app's card, an MCP server's question, the key
  dialog, a model's question, help, the palette, the history's search),
  nowhere. Between turns flow-listen closes the microphone and Flow asks
  it to listen again at once; a turn, a card's answer and dictation take
  the same listen in turn (`follow_wants`), never closing it, the purpose
  changing once the turn being spoken is heard.
- **The words** come once the user pauses (flow-listen's 0.7 s): they're
  put in the panel's input, and the input is marked as spoken
  (`VoiceMode::heard`, drawn as a 🎙 before the text and a line under the
  input that shortens as the send nears). flow-listen is asked to listen
  again at once, so **speaking again adds to them**, the line held while
  someone speaks.
- **Sent** `voice.send_after` (1.5 s; Off waits for Enter) after the last
  words, through `submit_ai` as Enter sends a typed message, so a spoken
  message is kept as a typed one is (the panel's `sent`, the journal's
  `ask`, `looks_secret` keeping secrets out of both).
- **A key or a click in the input** before then keeps the words there
  (`VoiceMode::kept`): not sent until Enter. Words heard meanwhile are
  added to them, still kept.
- **Typing** in an empty input while voice mode listens keeps it the
  same way.
- **Nobody speaking** for `voice.idle` while it listens for a turn, the
  assistant idle and Flow silent, ends voice mode; 0, at first (Off),
  never. The time counts from when listening began, after the last
  words, reply or card.

## Dictation

Words put at the input's caret, never sent, with voice mode on or off.

- **`/dictate`** listens for one turn; its words go where the caret is.
- **A key held** (`Command::Dictate`, `keys::TABLE`'s `dictate`, no key at
  first, set in Settings' Keys) listens while it's held: each turn heard
  meanwhile goes at the caret, and letting it go ends it, a turn already
  begun still heard to its end (flow-listen has no word for "end the turn
  now", and `hold` drops what it heard). The key's release reaches Flow
  through `on_key`'s released events, which only this key takes.
- **With voice mode on**, a dictation turn takes the next turn's place:
  its words aren't marked as spoken and aren't sent.
- **With voice mode off**, flow-listen is started for it and kept,
  microphone closed, for `voice.idle` after the last dictation, so the
  model stays loaded for the next; then it ends, saying nothing. The pill
  says `🎙 dictating`, lit red, while it listens.
- Outside voice mode it never listens while the assistant works, Flow
  speaks or something voice mustn't answer is in front (`voice::wants`);
  with it on, nor while Flow speaks: a key held then does nothing, and
  `/dictate` says why in a toast.

## The reply read aloud

- **What's read** (`voice::speakable`, from the reply's markdown): its
  prose, list items and headings, a link's words without its address.
  Left out, staying on screen: fenced blocks, inline code, tables, bare
  addresses and paths (a word with a `/` or `\` inside, or `~/`).
  Markdown's marks go (`**`, `#`, `>`, a list's bullets). Nothing left,
  nothing read.
- **When:** each finished piece of the reply, its `Entry::Assistant` text
  since the last piece read, ends where a tool call comes
  (`AiEvent::ToolCalls`) or the turn ends (`AiEvent::TurnDone`). Pieces
  wait their turn in `VoiceMode::to_say`, one `flow-say` at a time.
- **How:** `flow-say -f -`, the text on its standard input, killed when
  Esc stops it, voice mode ends or Flow quits. A piece mostly in Japanese
  (`voice::mostly_japanese`: more kana and kanji than Latin letters) is
  read with `-v voice.japanese` (`jf_alpha`), since a Kokoro voice speaks
  its own language alone; anything else in flow-say's own voice (the
  person's, or `af_heart`). With **Read replies aloud** off, nothing is
  read, and a card's question is still asked (below) where approving by
  voice is on.
- **After** the reading, Flow listens again. **Esc stops the speech**
  (and what waits to be read), first of anything Esc does in the panel.

## A TV, or others talking

Asked for by the user on 2026-12-19: a TV, or anyone else talking, was
heard as the user. Noise suppression doesn't help, a TV being speech, so
`voice.listen` (Settings' Listen, `voice::LISTEN_MODES`) says what's
meant for Flow:

- **Always** (at first): every turn, as above.
- **When called by name** ("name"): a turn counts only where it begins
  with Flow's name (`voice::called`: "Flow", "Flo" or "Floe" as Whisper
  writes it, after "hey", "hi", "ok" or "okay" or not, or "フロー" or
  "フロウ", a word of its own, so not "Flowers" or "Flow's"), the name
  taken off; the name said alone ("Flow.") lets the next turn within
  `CALLED_FOR`, 10 s, go without one (`Voice::called_at`). Anything else
  is dropped (`App::voice_called`), card answers too ("Flow, yes", the
  strip says, `voice.strip.answer_named`). Speech no longer stops a
  reading as it begins: a turn begun over a reply (`Voice::over_pending`)
  stops it once it's heard calling Flow, so neither a TV nor Flow's own
  voice through the speakers stops it, and a card's question isn't
  answered as it's read.
- **Only my voice** ("mine"; asked for on 2026-12-19, after the user asked
  whether flow-listen could tell people apart): only turns in the user's
  own voice count. See "Only my voice" below.
- **While a key is held** ("key"): `Command::HoldToTalk` (Hold to Talk,
  no key at first, set in Keys; caught in `on_key` as dictation's key
  is) opens the microphone while it's held (`Voice::talk`, `Talk`,
  `Now::key_mode`, `key_held`), its turn heard to its end once it's let
  go (`TALK_ENDING`, 1.5 s with nobody speaking). Pressed in any mode,
  it turns voice mode on and stops a reply being read, so on speakers
  Flow never hears itself over what's said. The strip says the key, or
  that it has none.

## Only my voice

Whisper writes down what's said, not who said it, so flow-listen gained a
second, small model that does (Flow-Listen's `DESIGN.md`, "Whose voice"):
WeSpeaker's CAM++, trained on VoxCeleb, 29 MB from Hugging Face, Apache
2.0, run on the processor in plain Rust through tract. It makes a turn's
sound into a voiceprint, 512 numbers that come out alike for one voice
and apart for another's; Flow compares them by their cosine.

- **Measured** (2026-12-19, flow-say's voices and the Mac's, two
  sentences and a "Yes, run it." each): a voice against its other
  sentence 0.83 to 0.94, its one-second "yes" against its sentence 0.60
  to 0.81, another voice at most 0.35 (flow-say's Bella and Heart, which
  may come from one speaker, up to 0.72). CAM++ was chosen over
  WeSpeaker's ResNet34-LM, which told them apart as well but took 0.26 s
  for 4 s of speech to CAM++'s 0.07 s. The user's own four sentences,
  through the MacBook Pro's microphone, scored 0.81 to 0.90 each against
  the other three. `voice.match_at`, how alike a turn must be, is 40 %
  at first (`voice::MATCH_AT`, 25 to 70 in Settings).
- **The model, the first time:** with Listen on Only my voice and
  flow-listen's `ready` saying `voices` false, nothing is listened to
  (`Now::ready` false, `App::voice_needs_voices`) and the strip asks for
  it as for Whisper's ("Only my voice needs a voice model to tell voices
  apart, 29 MB from Hugging Face", **Fetch**, **Not now**, which ends
  voice mode, `voice.voices_declined`). Fetch sends `{"fetch":
  "voices"}`, the strip shows its progress, and `voices` starts the
  listening. A fetch that fails asks again; a model that won't load
  leaves the strip saying so and nothing taken as the user's.
- **Learning the voice:** in Only my voice with none kept, Flow learns it
  first (`Voice::learning`, a `Learning`): the strip asks for four
  sentences read aloud (`voice.learn.1` to `.4`, `LEARN_SENTENCES`), each
  turn going to `App::voice_learned`, never the input. One shorter than
  1.5 s (`LEARN_LEAST`) or less than 0.5 alike the ones before
  (`LEARN_ALIKE`, `voice::learn`) is asked for again; a second unlike one
  in a row starts over, since the first may have been someone else. The
  four are kept as `voiceprint.json` beside config.toml
  (`voice::Voiceprint`, its model named, so one from another model isn't
  compared; written whole then renamed, 0600; `keep_voiceprint`,
  `read_voiceprint`), and the mean of them is the user's voice
  (`Voiceprint::likeness`; from 2026-12-20 the first voice profile,
  `docs/design/voice-profiles.md`). Settings' **Your voice** learns it again (the
  old kept until the new is, `App::learn_voice`) or forgets it (pressed
  twice, `forget_voice`).
- **A turn** asked for with `voices` (`Voice::asked_voices`, from
  `App::voice_weighs`) comes with its voiceprint; one not alike enough is
  dropped (`App::voice_is_mine`), the strip saying "Left a voice that
  isn't yours." for 3 s (`NOT_MINE_SHOWN`), card answers and dictation
  too. The likeness and the bar go to the log at debug.
- **Speaking over a reading** waits for the voice: speech beginning over
  it notes it (`Voice::mine_pending`) and stops nothing. About a second
  in (flow-listen's `voices::EARLY`, 1.5 s of the turn's sound kept),
  flow-listen tells a first voiceprint (`Told::Voice`); where it's the
  user's, the reading stops as it would at once in Always
  (`App::voice_early`, `voice_stopped_by_mine`), so a TV doesn't stop it.
  A turn too short for one ("stop") is weighed by its last voiceprint as
  it's heard, and stops the reading then.
- **Nothing leaves the computer:** flow-listen makes the voiceprints and
  hands them to Flow on its pipe; Flow keeps the user's in
  `voiceprint.json` and nowhere else. A short word is harder to tell than
  a sentence, so a "yes" may need saying again; the help says so.

## Speaking over a reply

Asked for by the user on 2026-12-19, after trying voice mode: speaking
while a reply's read stops the reading, as Esc does, and what's said is
the next turn. Until 0.1.52.3 it stopped as speech began, 250 ms into any
sound that passed for it, before anyone knew what it was; where it came
to nothing, the reply was read again from its start. The user found on
2026-12-22 that Flow so stopped for its own voice and for other sounds,
and asked that it listen meanwhile, and act only once it understands what
was said, or leaves it as noise:

- **The microphone stays open** while Flow reads a reply
  (`voice::Now::over`, from `App::spoken_over_may_stop`): with
  `voice.interrupt` on (Speak to interrupt, on at first), in voice mode,
  not for dictation, and while the assistant still works too (the text
  it wrote before a tool call): the user found on 2026-12-19 that the
  readings they couldn't speak over were those. A turn heard then waits
  in the input until the assistant's done (the strip says so,
  `voice.strip.after_work`), and as it's sent what was left to read
  goes unread.
  A card's question is spoken over too: see Approving by voice.
- **Speech beginning** (flow-listen's `speech: true`) stops nothing: the
  turn's noted as begun over the reading (`App::voice_began_over`, an
  `Over`), which goes on. Its `ReadOver` keeps what Flow can have read
  aloud meanwhile: the last `BEFORE_WORDS`, 10, of the piece before where
  it ended under `ECHO_AFTER`, 3 s; the pieces that end while it's
  spoken; and of the piece being read, from what was long past as it
  began (`long_past`, so what the user takes up from a minute before
  isn't its echo) to as many words as can have been read since
  (`reach`, generously, 3.5 words a second, or 8 Chinese or Japanese
  pairs, half a second more and two words over). The strip says it's
  working out what was said (`voice.strip.hearing_over`).
- **The words heard** decide (`App::voice_understood`, by
  `voice::meant`):
  - **Something said to Flow:** the reading stops there (`stop_reading`),
    and it's a turn, into the input and sent as any is.
  - **Only stopping it** (`voice::only_stopping`: the whole turn "stop",
    "wait", "OK", "thank you", "ストップ", "待って" and the like): the
    reading stops, and nothing goes to the assistant.
  - **Nothing** (a cough, a door, Whisper's dots, or a murmur, "mm-hmm",
    "uh", `voice::only_murmured`): the reading goes on. flow-listen says
    nothing of a turn Whisper made nothing of and listens on, so its
    `level`s coming again after `speech` false say so
    (`voice::came_to_nothing`); until 0.1.52.1 for Windows Flow waited for
    that turn's words until the next turn's came, and a card's answer
    heard meanwhile went into the input as a turn.
  - **Flow itself**, through the speakers and back in at the microphone:
    the reading goes on. `voice::past_echo` takes it off the turn's start
    phrase by phrase (`echo_of`: three quarters of a phrase, or more, is
    one run of what was read, word for word, Chinese and Japanese
    characters compared in pairs, since Whisper writes them without
    spaces), so what the user went on to say is kept. The first version,
    three in five of the words heard anywhere in the piece, took a user's
    answer that shared words with the question Flow was asking for its
    echo, on AirPods, and stopped listening there. A phrase with a word
    that turns Flow's around, which Flow didn't say ("don't delete the
    build folder" over "I can delete the build folder", `AGAINST`), is
    always the user's.
- **An output Flow hears itself through** (`sound::output_name`,
  CoreAudio's and WASAPI's default output's name; none on Linux, where a
  name alone wouldn't do: PipeWire's sink for an analog jack is one
  whether headphones or the speakers are in, its port telling them apart)
  has a strike in `App::voice_echoed` each time a whole turn was its echo
  (`heard_itself`), until voice mode next comes on. From the first:
  - its words misheard are taken off too (`echo_misheard`: half of a
    phrase of three words or more, in any order), and so are the phrases
    at the turn's end that are its words exactly, the reading having gone
    on after the user spoke;
  - a card's question is answered there only once it's been read, so
    nothing Flow says is ever taken for a yes.

  At `ECHO_STRIKES`, two, or at once for an echo of eight words or more
  (`voice::surely_echo`), the microphone's closed there while Flow reads
  and opened as it's done (`Now::echoes`), which a toast says.
- **A reading that fills the microphone:** speech that goes on for
  `voice::FILLED`, 20 s, as Flow reads is the reading itself
  (`App::voice_filled`): the turn's dropped, and the microphone's closed
  until the reading ends. The user found on 2026-12-22 that after a long
  reading a new command wasn't heard. flow-listen cuts a turn from 25 s on
  and writes each piece down before it hears anything else: with builds
  filling the PC's 32 cores, a piece of 30 s took it 44 s, and a minute's
  reading with a command after it 90 s.
- **The voice programs' priority:** on Windows they run a step above the
  normal one (`voice::command`). On that same busy PC a two-second command
  took 37 and 66 s to be written down at the normal priority, and 5 and
  7 s so.
- **What it costs:** Flow talks on until the user has finished and
  Whisper has written it down: flow-listen's 0.7 s pause, and on a PC's
  CPU some 1.5 s for a short turn (Flow-Listen's DESIGN.md). Esc stops it
  at once. On speakers with no echo cancelling (Windows and Linux) Flow's
  own voice covers the user's, so there it's Esc, or headphones.
  And flow-listen closes the microphone after each turn and opens it for
  the next, so a word said in that second is lost, and Bluetooth
  headphones cut the sound for a moment after a noise. All three are
  flow-listen's to better: see Left for later.
- **Only my voice stops sooner:** there the voice is known a second or so
  in (`voice_early`), so nothing but the user's own voice stops a
  reading, and it stops at once for it (`voice_spoken_over`), kept as a
  `Cut` until the words are heard: where they're nothing, it's read
  again from the piece it stopped in (`read_on`).
- **Just after a reading ends**, a turn heard within `ECHO_AFTER` has the
  last piece read's end (`Voice::last_read`) taken off its start the same
  way; where nothing's left, it's dropped and its output has a strike,
  so the end of a reply on the speakers is never sent as the user's
  message.
- **Where speaking can't stop it** (Speak to interrupt off, a card's
  question on an output Flow hears itself through, a high-risk card's
  "Are you really sure?"), the
  microphone's still open, and a turn begun as Flow reads goes nowhere
  (`Voice::deaf`): it may be Flow's own voice, and the user wasn't
  heard over it. flow-listen sends `closed` just before a turn's
  `heard`, which keeps it (`voice::still_deaf`); until 0.1.52.1 for
  Windows that `closed` cleared it, so nothing was ever dropped, and
  a yes said over a high-risk card's question went into the input as
  a turn (found on Windows, 2026-12-20).
- **Esc** still stops it.
- **Echo cancellation** (asked for by the user on 2026-12-19, as Flow
  heard itself on the speakers): flow-listen plays Flow's speech itself
  where it can, through the Mac's voice processing (Flow-Listen's
  `processing.rs`, `kAudioUnitSubType_VoiceProcessingIO`, FaceTime's),
  one audio unit that plays it and hears the microphone, taking the
  speech out of what's heard, turning steady noise down and evening out
  the voice's level. Its `ready` says `plays` (`Told::Ready`,
  `Voice::plays`); then `voice::speak_through` has flow-say write each
  piece to a WAV in the temporary folder (`-o`), asks flow-listen to
  `play` it by the piece's number (`Lines`, flow-listen's standard input
  shared with the speaking thread), and its `played` ends the piece
  (`Told::Played`); a piece stopped (Esc, speaking over it) sends `stop`
  (`voice::STOP`, `Speaker`'s drop, but where `Speaker::ended`). Tried on
  the Mac's speakers: a sentence played the old way was heard back
  almost word for word, played through the voice processing nothing
  (Flow-Listen's `examples/echo_probe.rs`). The unit takes one rate both
  ways, so Flow's speech plays at Whisper's 16 kHz, Kokoro's 24 kHz
  resampled. Where flow-listen can't play (an older one, a microphone
  chosen other than the default, Windows and Linux), flow-say plays it
  as before, and the echo check above stays for that.

## Changing the voice

Asked for by the user on 2026-12-19: "can you change your voice?" said
to the assistant changes the voice it's read in.

- **`change_voice`** (`ToolCall::ChangeVoice`), offered only while voice
  mode is on (`Toolset::voice`, from `AiSettings::voice`), never to a
  helper. Its one argument is a voice from an `enum` of flow-say's own,
  every one `flow-say -v '?'` lists (`voice::SPOKEN`, by language:
  English's 28, American and British, women's and men's; Japanese's 5;
  Chinese's 8; French's 1; Spanish's 3; Italian's 2; Brazilian
  Portuguese's 3; Hindi's 4), or `default`, flow-say's own English voice
  (the one it keeps for the person, `flow-say --person`, else Heart).
  The description lists each as it sounds, by language
  (`voice::voice_described`: "bm_george (George, British English, a
  man)"), so the model can choose what was asked for ("a man's voice",
  "a British one") or one unlike the voice now.
- **A Kokoro voice speaks its own language alone** (a French voice reads
  English text as French), so each language has a voice of its own
  (`voice.english`, `japanese`, `chinese`, `french`, `spanish`,
  `italian`, `portuguese`, `hindi`), and a reply is read in the voice of
  the language it's mostly written in (`voice::reply_language`: kana for
  Japanese, Chinese characters without them for Chinese, Devanagari for
  Hindi; among Latin letters the little words each language uses most
  and its accents, English unless another is clearly ahead, so a word or
  two of French in an English reply leaves it English;
  `voice::reading_voice`). The user asked on 2026-12-19 why the French
  and Chinese voices weren't there.
- **Any voice for any language** (asked for the same day: "allowing any
  voice to speak English, for example Siwis"): each language's row lists
  every voice, its own first (`voice::row_voices`, another's shown with
  its language, `settings.voice_lent`), and `change_voice` takes
  `reads`, the language it's set for (its own, left out). flow-say is
  handed the reply as it is, in that voice, which reads it the way it
  reads its own language (espeak-ng's for French reads English words as
  French would, and digits as French numbers): the user tried Siwis so
  and chose it, "not perfect English, but just as the model would speak
  an English input". The other way was tried too and left: a blend led
  by an English voice at a share of 0.001 (`af_heart:0.001+ff_siwis`;
  flow-say's blend speaks its first voice's language) reads proper
  English in Siwis's sound, Whisper hearing it back word for word.
- **Mixes** (asked for by the user on 2026-12-19): flow-say reads a
  blend as `-v af_heart:60+ff_siwis:40` (each voice with its share, the
  blend reading as its first voice does), so a voice in `[voice]` may be
  one: `change_voice` takes `mix`, two to `voice::MOST_MIXED` (4) voices
  each with its share as a percentage (equal where left out), made by
  `voice::mixed` (whole percents of their sum, each at least one, each
  voice once, all flow-say's: `known_voice`), set for `reads` or its first
  voice's language (`language_of`). Settings shows a mix in force as the
  last choice of its row ("Mix: af_heart 60% + ff_siwis 40%",
  `voice::mix_label`, `settings.voice_mix`), another choice replacing it.
- **What it does** (`voice::change_voice`): the voice becomes the
  voice of `reads`, or of its own language (English's empty for
  `default`, which is English's alone); saved at once, and the next piece
  in that language read takes it. The model is told that a voice set for
  another language reads it with its accent, which the user may want, so
  "a French voice" while it's answering in English is Siwis reading
  English (`reads: en`), and replies in French only where the user asks
  for them. It answers the model in
  English with the voice before and after, or why not (already so, not a
  voice of flow-say's). It needs no approval, in either mode, as
  `set_steps` doesn't: it changes only what the user hears, at their
  word, and they can ask it back. `parse_call` refuses any name not in
  the list, so a voice Flow doesn't know never reaches flow-say.
- **`VOICE_PROMPT`** tells the model to call it when asked, then say a
  short line, which is read in the new voice.
- **Settings' rows** show and change the same: a row for each language
  (`SettingId::VoiceOf`, its place in `SPOKEN`; English's first choice
  flow-say's own).

## What the assistant is told

`ai::VOICE_PROMPT`, added to the system prompt while voice mode is on
(`AiSettings::voice`, from `App::agent_settings`, the agent configured
again as voice mode turns on and off): the user is speaking and
listening; their messages are Whisper's text of what they said and may be
misheard, names, numbers and codes most of all, so ask when such a word
matters; answer in a few short sentences of plain speech, no lists or
tables unless asked; put any command, code, path or address in a fenced
block or a code span, which is shown and not read; don't run flow-say or
`say` yourself, Flow reads your replies aloud; Flow asks the user about
your tool calls itself.

**Told for certain** (asked for by the user on 2026-12-20, agreed that
day): in voice mode the assistant said it couldn't hear the user and
that nothing in its instructions said voice mode was on. Why wasn't
found: Flow logged nothing of voice mode, and either the words came by
dictation, which isn't voice mode, or the model overlooked a prompt that
named voice mode only in its heading. So it's told three ways, and can
look:
- **The prompt says it outright:** `VOICE_PROMPT` begins "Voice mode is
  on", and ends with the voice settings in use in Flow's words
  (`voice::settings_told`: Listen's choice, Speak to interrupt, approving
  by voice, the reading voices, send after, Stop after), the agent
  configured again when Settings' Voice changes them.
- **Each spoken message says so:** a message heard in voice mode carries
  a line in its context block (`<voice>spoken: Whisper's text of what the
  user said</voice>`), and one dictated (`/dictate`, its key) says
  dictated, so which messages were spoken stays in the conversation
  after voice mode ends, and one typed while it's on says nothing.
- **It can look, and change a few:** the assistant's own
  `flow_settings` (`SettingsAsker::Tool`) reads `voice.*` (`get`,
  `list`, `describe`), and sets only what can't open the microphone or
  answer for the user (`voice::TOLD_MAY_SET`: Send after, Read replies
  aloud, Speak to interrupt, Stop after), and Listen only to hear less
  (`TOLD_MAY_NARROW`, `may_set_to`: mine, name or key, never always,
  which a reset doesn't put back either; agreed 2026-12-20, after a TV
  and people talking were heard as the user). The microphone, the
  languages and model heard, approving by voice and Voice match stay the
  user's, and the voice has `change_voice`. Programs in a tab still see
  none of it (`open_to_programs`).
- **The log says it:** voice mode on and off, dictation, and each turn
  sent (its length, never its words) at info, so a report like this one
  can be traced.
- Tests hold `VOICE_PROMPT` and its settings line to voice mode, and the
  spoken line to the messages heard.
- **Tried on the Mac, 2026-12-20:** told it was on, it said so. Asked to
  send words later, it set `voice.send_after` to "3.0", then 3, each
  refused, as `settings_act` matched a choice exactly (3.0 the number
  alone): a value now takes the kind of the setting's where it plainly
  means one (`of_kind`: a number or switch as text, a whole number for a
  fraction), and `settings::allows` compares choices as numbers. A noise
  heard as a few odd words was acted on as a request for another voice,
  `change_voice` needing no yes: `VOICE_PROMPT` now says such a message is
  likely noise or someone else, to ask and act on nothing, and to change
  the voice only when plainly asked. When such messages keep coming, it
  offers to hear only the user's voice or what begins with "Flow", and
  with their yes sets `voice.listen`. "That's enough talking for now",
  which it didn't take as asking to stop, is among `ends_voice`'s.

## Approving by voice

With `voice.approve` on and flow-say there, while a card waits
(`AiPanel::awaiting`, `JobState::Awaiting`) Flow reads it out and listens
for the answer (`listen` `for: answer`, which ends after 0.5 s of quiet).

- **The question**, in Flow's own words (`voice.ask.*`, both locales),
  after the card's own: a command's explanation (`ToolCall::RunCommand`'s
  `explanation`), then "May I run it?"; an MCP server's tool, "May I use
  {tool} from {server}?"; a plan to work on its own, its goal, then "May
  I work on this on my own?"; anything else, the card's title, then "May
  I?". The model's words come first and Flow's last, so nothing it writes
  can stand in for the question.
- **The answer** is the whole turn (`voice::answer`), matched in English
  and Japanese whatever the interface's language, a phrase at a time as
  Whisper's punctuation parts them, case aside. A phrase is a whole yes
  or no (yes, yeah, yep, sure, okay, go ahead, run it, do it, sounds
  good, はい, お願いします, どうぞ, 実行して, 実行してください; no, nope,
  skip, stop, cancel, don't, not now, いいえ, いや, やめて, キャンセル), or
  English words that are all yes words, no words and the few that go
  with them (`YES_WORDS`, `NO_WORDS`, `ANSWER_WORDS`: "Yes, go ahead and
  run it please"), a no word making it a no, since skipping does no
  harm; or Japanese of nothing but those phrases ("はい実行して"). A
  phrase of only "please" or "thanks" goes with the rest. Every phrase
  must answer, and the same: "Yes, and then delete the rest", "Run it in
  the other folder", "Run it again" and "Yes. No." are no answer. The
  first version took the whole turn as one of a list, so "Yes, run it"
  wasn't an answer, and Flow asked again: the user found it lagged.
- **Answered as it's asked:** where Speak to interrupt is on, the
  microphone is open for the answer while the question's read (`wants`
  with `over` and a card), so a yes said as soon
  as the user knows isn't cut off by the microphone opening after
  flow-say ends, which the user found slow. The question's read on until
  a yes or a no is heard over it, which stops it and counts
  (`voice_answered`), its echo taken off first; a noise, or anything
  else said meanwhile, leaves it to be read, and isn't its one wrong
  answer. It waits up to `TURN_WAIT`, 6 s, for a turn still being heard
  over the reply before it, so a yes to it isn't more of that turn. Where all that was heard was Flow itself, a question on that
  output is heard only once it's read from then on (one strike ends it
  for questions). In Only my voice the user's voice stops the question as
  it's known (`Ask::spoken_over`). No question's own words are an answer
  (`voice::tests`). A high-risk card's first question is answered so
  too, a yes said over it its first yes (asked for on 2026-12-20, after
  a yes said over it on Windows wasn't heard; until then its yes counted
  only after its question was read in full); "Are you really sure?" is
  heard to its end (`Asking::answered_as_asked`).
- **High risk is asked twice** (`voice::Asking`): a command rated high
  (the card's rating, `command_risk_in` with the model's), a plan to work
  on its own, and anything asked while it works on its own (`own_asks`).
  Flow says "This is high risk: {why}. Are you sure?", and after a yes,
  "Are you really sure?"; only two yeses run it. `{why}` is Flow's own:
  `own::Why`'s words where `own::decide` gives one (rights, a restart,
  what Flow always asks, a program it can't read, a secret), else "the
  command is rated high risk", "it would work on its own". Each yes is a
  turn of its own, the second heard after "Are you really sure?" was read
  in full; "yes, yes" in one turn is one.
- **A no** skips, as Skip does (`Approval::Skip(None)`).
- **Anything else, or nothing for 20 s** (`voice::ANSWER_WAIT`), and Flow
  says once "Please say yes or no, or use the card"; the second time it
  says "I'll leave it to the card", and what's heard is a turn again,
  the card left to the keys. Keys and clicks work all the while, and answering
  them stops what Flow is saying.
- **The card says so:** its result reads "Approved by voice", or
  "Approved by voice, twice" for high risk (`card.voice_yes`,
  `card.voice_yes_twice`), and the command's journal step carries it.
- **Never by voice:** an MCP server's form or link (`server_ask`'s
  `AskCard`), an outside app's card (`McpAsk`: another app's request,
  not this conversation), a password a command waits for, the model
  file's question, and Settings: what's heard while any of them is in
  front goes nowhere.

## When it stops on its own

Each says so in a toast, and the pill goes.

- **Put away or minimized:** `App::put_away_now`, and a window found
  minimized or hidden as `about_to_wait` tends voice mode.
- **The screen locked:** `Platform::screen_locked()`, read each second
  while voice mode is on: on the Mac CoreGraphics' session dictionary
  (`CGSessionCopyCurrentDictionary`'s `CGSSessionScreenIsLocked`, read in
  `macos/src/window.rs` beside its other CoreGraphics calls); on Windows
  Remote Desktop Services' word on Flow's session
  (`WTSQuerySessionInformationW`'s `WTSSessionInfoEx`, its flags
  `WTS_SESSIONSTATE_LOCK` or `_UNLOCK`, read in `windows/src/system.rs`
  beside the power's), which Win+L, a screen saver that locks and another
  user switched to all set. A poll each second, as the Mac's is, rather
  than `WTSRegisterSessionNotification`'s messages, which would need a
  window procedure of Flow's own beside winit's. On Linux logind's word
  on the session, its `LockedHint`, which GNOME's and KDE's lock screens
  set as they lock (`linux/src/screen_lock.rs`, 2026-12-21), asked of the
  session `auto` names (the caller's, else the user's display session,
  since Flow started from GNOME's launcher runs in an app's scope outside
  any session). Flow has no D-Bus library, so `busctl` asks (else
  `gdbus`, then `dbus-send`, as `notify.rs` asks), 3 ms a time, on a
  thread of its own (`flow-screen-lock`) once a second while it's being
  read, the read giving what it last found, so the window never waits on
  a process; with nothing reading it for 5 s the thread ends. A desktop
  that never sets the hint leaves the lock unknown there, and the other
  stops still hold.
- **Nobody speaking for `voice.idle`**, where it's set (Off, never, at
  first).
- **The microphone's errors:** `microphone-refused`, `microphone-silent`,
  `no-microphone`, `microphone` (it stopped), each in the user's words.
  `microphone-silent` on the Mac says Flow may have been refused the
  microphone, that System Settings → Privacy & Security → Microphone
  changes it, and that Flow then reopens (macOS gives a no as silence,
  not an error); on Windows it names "Let desktop apps access your
  microphone" and a muted or virtual microphone. `model` and `fetch`
  errors say the model couldn't load or be fetched; `asked` goes to the
  log alone. But `microphone-silent` from a microphone that has worked
  since flow-listen started (`Voice::sounded`: speech or words heard) is a
  hiccup: Flow listens again after `SILENCE_PAUSE`, a second, and ends
  voice mode only at the `SILENCES`th in a row, three. Bluetooth
  headphones give exact silence for a moment as they switch to a
  headset's sound, which ended voice mode twice on AirPods on
  2026-12-19, a reply in French being read each time.
- **flow-listen ending** by itself (it crashed) ends voice mode, saying
  so.

## Turning it off by voice

Asked for by the user on 2026-12-20, agreed that day: saying so ends
voice mode, as Talk does.
- **Flow hears it itself:** a turn that's nothing but asking it to stop
  listening (`voice::ends_voice`, matched whole as `only_stopping` is:
  "stop listening", "stop voice mode", "turn off voice mode", "voice mode
  off", "turn voice off", "you can stop listening"; 音声モードを終了,
  音声モードをオフ, 聞くのをやめて), after Flow's name where Listen is by
  name, ends it: nothing goes to the assistant, what's being read stops,
  Flow says "Voice mode off." (`voice.said_off`, in the reading voice),
  the microphone closes and the toast says so. While a card waits it's no
  answer: voice mode ends and the card is left to the keys.
- **Or the assistant does:** `end_voice_mode` (voice mode's alone, as
  `change_voice` is; no approval, since it only closes the microphone),
  for other words ("that's enough talking for now"). Flow ends voice mode
  once that reply has been read.
- **Never on:** nothing the assistant or a program does turns voice mode
  on: Talk, `/talk`, its key, Hold to Talk's and the palette alone do.

## Bluetooth headphones

AirPods and other Bluetooth headphones, both the microphone and the
output, switch to a headset's sound as their microphone opens, and back
as it closes, cutting what's playing for a moment: the start of a reply
was cut while speaking over replies opened the microphone as the reading
began (found 2026-12-19). So a piece isn't read until the microphone is
as it'll be while it's read (`App::voice_now(true)`, the same
`voice::wants` follow_wants goes by) and has been so for `MIC_SETTLE`,
600 ms (`Voice::mic_since`, from flow-listen's `open` and `closed`), or
`MIC_WAIT`, 2.5 s, has passed (`speak_next`, `Voice::mic_wait`). A reply
being read stays listened over though a card comes meanwhile (its
question waits, kept by a reading spoken over), and a listen goes from a
turn to a card's answer and back without closing (`follow_wants`), so
the microphone is never closed or opened in the middle of a reading. A
reading begins up to a second or so later for it, where the microphone
wasn't open already. The manual suggests the computer's own microphone
with Bluetooth headphones, which keeps their full sound throughout.

## The voice strip

A line above the input while voice mode is on (`ui::draw_voice`), what
it's doing in words and a meter: "Listening…" with the level as a bar;
"Hearing…" while the turn is turned into text; "Sending in 1.5 s, a key
keeps it"; "Kept: Enter sends it"; "Speaking… Esc stops it." (or
"Speaking… Say “stop”, or what you want next. Esc stops it at once." while
speaking over it stops it, and "Working out what was said" while a turn's
heard over it); Flow's question while it
asks one ("Are you really sure? Say yes or no."), so it's seen as well as
heard; the model's question and its progress. Readers get it as a polite
live region.

## Settings

A **Voice** section (`Section::Voice`, after the Assistant's), its keys
under `[voice]` (`config::VoiceConfig`):

| Row | Key | Choices |
| --- | --- | --- |
| Send after | `voice.send_after` | Off (Enter), 1, 1.5, 2, 3 s; 1.5 at first |
| Approve by voice | `voice.approve` | on |
| Stop after | `voice.idle` | Off (never), 1, 2, 5, 10 min; Off at first |
| Languages heard | `voice.languages` | Automatic (the interface's and the system's that Whisper knows, from `Platform::languages`), English, Japanese, English and Japanese |
| Model | `voice.model` | Whisper large-v3-turbo (574 MB), Whisper small (264 MB) |
| Microphone | `voice.microphone` | the system's default, then each `flow-listen --devices` lists, read as Settings opens on a `flow-voice-devices` thread |
| Read replies aloud | `voice.read_aloud` | on |
| Listen | `voice.listen` | Always (at first), Only my voice, When called by name, While a key is held |
| Voice profiles | `voice-profiles.json` | Add a voice…, each profile's Use, Learn again, Rename… and Forget (`docs/design/voice-profiles.md`) |
| Voice match (Only my voice) | `voice.match_at` | 25 to 70 %, 40 at first |
| Speak to interrupt | `voice.interrupt` | on |
| English voice | `voice.english` | flow-say's own (empty, at first), then its 28 English voices |
| Chinese, French, Spanish, Italian, Portuguese, Hindi voice | `voice.chinese`, … | every voice, the language's own first |
| Japanese voice | `voice.japanese` | jf_alpha, jf_gongitsune, jf_nezumi, jf_tebukuro, jm_kumo |

Voice mode's key and dictation's are in Keys. `flow-settings` sees none of it
(`open_to_programs` leaves `voice` out): a program in a tab must not turn
the user's microphone on or approving by voice off.

## Words, help and the manual

Every string in `core/locales/en.json` and `ja.json` (`voice.*`, and the
rows' under `settings.voice_*`); help's `Page::Voice` (`flow-help voice`),
linked from the assistant's page; the manual's `docs/manual/voice.md`,
in the README's Documentation; the README's Why Flow gets a line.

## Snapshots

Made up, hearing and saying nothing (`App::show_voice`):
- `voice.png`: a made-up conversation, voice mode on, a spoken message in
  the input with its mark, the strip saying it sends in 1.5 s, the pill
  lit red.
- `voice-approve.png`: a high-risk command's card waiting, the strip
  asking "Are you really sure? Say yes or no.", the pill speaking.

## What it leaves

For `docs/design/untrusted-output.md`: a voice in the room (a video, a
call) is taken as the user's, unless Listen is Only my voice, where it's
taken only as far as it sounds like theirs: a voice alike enough, or a
recording of the user, still is. What's heard shows before it goes, cards
are read aloud before a yes counts, and high risk needs two. Speaking
over a reply only stops its reading, and what's said is a turn like any
other, shown before it goes; a card's question is never listened over.
Headphones keep flow-say's voice and others out of the microphone. Nothing heard is
kept but the message it becomes; flow-listen keeps what it hears in
memory alone.

## Tests

- `voice.rs`: the lines both ways; what's read of a reply's markdown;
  Japanese told from English; the answers matched; the double yes, the
  reminder and leaving it to the card; what `next` does in each state,
  a reply being read listened over only where it may be; Flow's own
  words heard back told from the user's, and a turn that only stops it;
  the languages from the interface's and the system's.
- `voice.rs`, Only my voice: the `voice` lines and `voices` asked; a
  voice's likeness to the mean; a sentence learned only long enough and
  alike; the voiceprint kept 0600 and read back only from this model.
- Flow-Listen: the filter bank against the Fourier transform and its mel
  bins; with the real models, a voice alike in two sentences and apart
  from two others, and a turn's first voiceprint told before it ends,
  like its last.
- `settings.rs`: the section's rows and keys; `flow-settings` refused
  `voice`; Your voice and Voice match shown only for Only my voice.
- `access.rs`: the pill as a toggle.
- By hand on the Mac, the user speaking: a turn sent, one kept, a reply
  read, a card approved, a high-risk one twice, a no, dictation by
  `/dictate` and by a key held, each stop, a reply spoken over with
  headphones and on the speakers; Only my voice's model fetched, the
  user's voice learned, a TV left unheard.
- By hand on Linux, 2026-12-21 (Ubuntu 26.04, GNOME 50 on Wayland,
  PipeWire, a microphone on the analog jack, headphones; a test copy of
  0.1.52.3 with a scratch HOME, flow-say 0.1.5.1 and flow-listen 0.1.1
  built for Linux): voice mode on, and off by voice twice (the assistant's
  `end_voice_mode` after "Can you turn off voice?", ended once its reply
  was read); turns sent, two said one after another joined into one
  message; readings spoken over; a card approved by a yes said over its
  question; the reading voice changed to French by asking; a high-risk
  card (`sudo -k`, heard as "pseudo minus k") run only after its second
  yes, a yes said while Flow read dropped, the journal saying "Approved
  by voice, twice". Asked to turn off talking, the assistant set
  `voice.read_aloud` off through `flow_settings`, a card approved by
  voice. Not tried there, the user stopping the tries: the speakers,
  "stop" alone, a cough at a card, the Listen choices, dictation, voice
  profiles, "stop listening" and the screen lock (logind's `LockedHint`
  was read as false by `busctl`, from an app's scope, but never seen
  locked; GNOME 50's shell calls logind's `SetLockedHint`, which its
  library names, so it should be).

## Left for later

- Only my voice: several people's voices learned, and a voice brought up
  to date from turns that were surely theirs: built as voice profiles
  (`docs/design/voice-profiles.md`, 2026-12-20).
- From flow-listen's backlog: echo cancellation on Windows and Linux
  (speexdsp's or WebRTC's), and with a microphone chosen other than the
  default, so a reading on the speakers can be spoken over; words told
  while the user's still speaking, so a reading stops sooner than the end
  of what they say; the microphone kept open from one turn to the next;
  replies read as they come.
