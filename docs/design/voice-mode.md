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
  which ends it; it's killed if it hasn't ended a second later.
- **What Flow says** (`voice::Ask`, a JSON line each, at most 64 KiB):
  `{"listen": {"languages": [...], "for": "turn" | "answer", "device":
  "…"}}`, `{"hold": true}`, `{"fetch": true}`.
- **What it hears back** (`voice::Told`): `ready`, `missing` (the bytes
  to fetch), `fetching` (done and of), `open` and `closed` (the
  microphone), `level` (about ten a second, for the meter), `speech` true
  and false, `heard` (text and language), and `error` with its kind. A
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

- **Listening** goes on only while nothing else holds it
  (`voice::next`, below): the assistant isn't at work (`AiPanel::busy`,
  a tool batch), Flow isn't speaking or has nothing waiting to be read,
  no card waits, and nothing of Flow's own is in front that voice must
  never answer (Settings, an outside app's card, an MCP server's
  question, the key dialog, a model's question, help, the palette, the
  history's search). Otherwise Flow sends `hold`, and the microphone
  closes, so the system's own sign tells the truth.
- **The words** come once the user pauses (flow-listen's 0.7 s): they're
  put in the panel's input, and the input is marked as spoken
  (`VoiceMode::heard`, drawn as a 🎙 before the text and a line under the
  input that shortens as the send nears). flow-listen is asked to listen
  again at once, so **speaking again adds to them**, the line held while
  someone speaks.
- **Sent** `voice.send_after` (1.5 s; Off waits for Enter) after the last
  words, through `submit_ai` as Enter sends a typed message, so a spoken
  message is kept as a typed one is (the panel's `sent`, the journal's
  `ask`, `looks_secret` keeping secrets out of both). The microphone
  closes as it goes and stays closed while the assistant works.
- **A key or a click in the input** before then keeps the words there
  (`VoiceMode::kept`): no send, the microphone held until the input is
  sent or emptied, so what's being corrected isn't added to.
- **Typing** in an empty input while voice mode listens holds the
  microphone the same way.
- **Nobody speaking** for `voice.idle` (2 minutes) while it listens for a
  turn ends voice mode. The time counts from when listening began, after
  the last words, reply or card.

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
- It never listens while the assistant works, Flow speaks or a card
  waits (`voice::next`): a key held then does nothing, and `/dictate`
  says why in a toast.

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
  Interrupting a reply by speaking needs echo cancellation, and is in the
  backlog.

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
- **The answer** is the whole turn and nothing else (`voice::answer`),
  matched in English and Japanese whatever the interface's language, case
  and punctuation aside: yes, yeah, yep, sure, okay, ok, go ahead, run
  it, do it, はい, ええ, うん, お願いします, どうぞ, 実行して; no, nope, skip,
  stop, cancel, don't, いいえ, いや, やめて, キャンセル. "Yes, and then
  delete the rest" is no answer.
- **High risk is asked twice** (`voice::Asking`): a command rated high
  (the card's rating, `command_risk_in` with the model's), a plan to work
  on its own, and anything asked while it works on its own (`own_asks`).
  Flow says "This is high risk: {why}. Are you sure?", and after a yes,
  "Are you really sure?"; only two yeses run it. `{why}` is Flow's own:
  `own::Why`'s words where `own::decide` gives one (rights, a restart,
  what Flow always asks, a program it can't read, a secret), else "the
  command is rated high risk", "it would work on its own". Each yes is a
  turn of its own, heard after its question was read in full; "yes, yes"
  in one turn is one.
- **A no** skips, as Skip does (`Approval::Skip(None)`).
- **Anything else, or nothing for 20 s** (`voice::ANSWER_WAIT`), and Flow
  says once "Please say yes or no, or use the card"; the second time it
  says "I'll leave it to the card" and holds the microphone until the
  card is answered. Keys and clicks work all the while, and answering
  them stops what Flow is saying.
- **The card says so:** its result reads "Approved by voice", or
  "Approved by voice, twice" for high risk (`card.voice_yes`,
  `card.voice_yes_twice`), and the command's journal step carries it.
- **Never by voice:** an MCP server's form or link (`server_ask`'s
  `AskCard`), an outside app's card (`McpAsk`: another app's request,
  not this conversation), a password a command waits for, the model
  file's question, and Settings: voice holds the microphone while any of
  them is in front.

## When it stops on its own

Each says so in a toast, and the pill goes.

- **Put away or minimized:** `App::put_away_now`, and a window found
  minimized or hidden as `about_to_wait` tends voice mode.
- **The screen locked:** `Platform::screen_locked()`, read each second
  while voice mode is on: on the Mac CoreGraphics' session dictionary
  (`CGSessionCopyCurrentDictionary`'s `CGSSessionScreenIsLocked`, read in
  `macos/src/window.rs` beside its other CoreGraphics calls). Windows'
  (`WTSQuerySessionInformation`'s lock flag) and Linux's (logind's
  `LockedHint`) are written when Flow is next built on those systems; until
  then the default says it doesn't know, and the other stops still hold.
- **2 minutes with nobody speaking** (`voice.idle`).
- **The microphone's errors:** `microphone-refused`, `microphone-silent`,
  `no-microphone`, `microphone` (it stopped), each in the user's words.
  `microphone-silent` on the Mac says Flow may have been refused the
  microphone, that System Settings → Privacy & Security → Microphone
  changes it, and that Flow then reopens (macOS gives a no as silence,
  not an error); on Windows it names "Let desktop apps access your
  microphone" and a muted or virtual microphone. `model` and `fetch`
  errors say the model couldn't load or be fetched; `asked` goes to the
  log alone.
- **flow-listen ending** by itself (it crashed) ends voice mode, saying
  so.

## The voice strip

A line above the input while voice mode is on (`ui::draw_voice`), what
it's doing in words and a meter: "Listening…" with the level as a bar;
"Hearing…" while the turn is turned into text; "Sending in 1.5 s, a key
keeps it"; "Kept: Enter sends it"; "Speaking…"; Flow's question while it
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
| Stop after | `voice.idle` | 1, 2, 5, 10 min; 2 at first |
| Languages heard | `voice.languages` | Automatic (the interface's and the system's that Whisper knows, from `Platform::languages`), English, Japanese, English and Japanese |
| Model | `voice.model` | Whisper large-v3-turbo (574 MB), Whisper small (264 MB) |
| Microphone | `voice.microphone` | the system's default, then each `flow-listen --devices` lists, read as Settings opens on a `flow-voice-devices` thread |
| Read replies aloud | `voice.read_aloud` | on |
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
call) is taken as the user's. What's heard shows before it goes, cards
are read aloud before a yes counts, and high risk needs two. Headphones
keep flow-say's voice and others out of the microphone. Nothing heard is
kept but the message it becomes; flow-listen keeps what it hears in
memory alone.

## Tests

- `voice.rs`: the lines both ways; what's read of a reply's markdown;
  Japanese told from English; the answers matched; the double yes, the
  reminder and leaving it to the card; what `next` does in each state;
  the languages from the interface's and the system's.
- `settings.rs`: the section's rows and keys; `flow-settings` refused
  `voice`.
- `access.rs`: the pill as a toggle.
- By hand on the Mac, the user speaking: a turn sent, one kept, a reply
  read, a card approved, a high-risk one twice, a no, dictation by
  `/dictate` and by a key held, each stop.

## Left for later

- Windows' and Linux's screen lock, as above.
- From flow-listen's backlog: interrupting a reply by speaking, words
  shown while speaking, replies read as they come.
