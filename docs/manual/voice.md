[← Flow's manual](../../README.md#documentation)

# Voice mode

Voice mode lets you talk with the [assistant](assistant.md) and hear its
replies: you say what you want, your words go as your message, and the
reply is read aloud. You can also answer the assistant's cards by voice,
and dictate into its input.

![The assistant's panel in voice mode: a spoken message in the input, about to be sent, and the title bar's pill lit red](../screenshots/voice.png)

## What it needs

Two of Flow's [apps](flowapp.md):
- **flow-listen** hears you, on this computer, with OpenAI's Whisper
  (large-v3-turbo, through whisper.cpp). What it hears is kept in memory
  only, never written to disk or sent anywhere, and dropped once it's
  text.
- **flow-say** reads aloud, in Kokoro's voices.

Install them in a tab with `flowapp install flow-listen flow-say`, or in
Settings' **Apps**. Without flow-say, voice mode still hears you, but the
replies stay on screen and cards are answered with the keys alone.

The first time voice mode starts, Flow asks to fetch Whisper's model, 574
MB from Hugging Face, in a strip over the panel's input: **Fetch**, or
**Not now** (Esc). On the Mac, the first time the microphone opens, macOS
asks whether Flow may use it.

Flow runs only the copies flowapp installed, never a program of the same
name found elsewhere on the PATH.

## Turning it on and off

- **Talk**, beside Attach at the end of the panel's input;
- `/talk` in the panel;
- **Voice Mode** in the [command palette](terminal.md#the-command-palette);
- its own key, which has none at first: set one in Settings' **Keys**
  ([Flow's keys](keys.md#changing-flows-keys)).

While it's on, the title bar's **🎙 voice** pill says so: dim while the
microphone is closed, **🎙 listening** in red while it's open, **🔊
speaking** while Flow reads aloud. A click on it ends voice mode, and so
do Talk again, closing the panel, and Esc when nothing else in the panel
takes it.

Or say so. "Stop listening", "turn off voice mode", "voice mode off" or
"mic off" said alone (in Japanese 音声モードを終了, 聞くのをやめて,
マイクをオフ and the like) ends it at once: Flow stops what it's reading,
says "Voice mode off." and closes the microphone. Said while a card
waits, it's no answer: the card is left to the keys. Ask in other words
("that's enough talking for now") and the assistant ends voice mode
itself, once its reply has been read. Only you turn it on again.

A strip over the input says what it's doing: listening, with a meter of
how loud it hears you; hearing; sending; speaking; or the question Flow
just asked aloud.

## Talking

Speak, then pause. A moment after you stop, your words show in the input,
its › in red, and a red line along its foot shortens until, 1.5 s later,
they're sent as your message, just as if you'd typed them and pressed
Enter.
- **Speaking again** before then adds to them.
- **A key or a click in the input** keeps them there to correct; Enter
  sends them. Words you say meanwhile are added, still kept.
- **Send after** in Settings' **Voice** changes the 1.5 s, or makes it
  wait for Enter.

From Talk until you turn it off, the microphone stays open, and the
system's own sign (the Mac's orange dot, Windows' microphone in the
taskbar) stays on. While the assistant works, what you say waits in the
input and goes once it's done. While Settings, help, the palette or
another app's question is in front, what you say goes nowhere.

## The reply read aloud

Each piece of the reply is read as it's finished: what it said before a
tool call, and the rest when it's done. Its prose, list items and headings
are read; its code, commands, tables, paths and links' addresses aren't,
and stay on screen. While voice mode is on, the assistant is told you're
listening, so it answers in a few short sentences and puts commands in
blocks of their own.

A reply mostly in Japanese is read in a Japanese voice (**Japanese voice**,
`jf_alpha` at first), since each Kokoro voice speaks its own language
alone; anything else in flow-say's own voice. **Esc** stops the reading.
**Read replies aloud** turns it off.

### Speaking over a reply

You don't have to wait for Flow to finish: say what you want while it
reads a reply, even while the assistant is still at work. Flow listens as
it reads, and reads on until it has made out your words, a moment after
you've said them; then the reading stops, and what you said is your next
message, sent as any is (once the assistant's done, if it's still
working). A word that only stops it, "stop", "wait", "OK", "thank you",
"ストップ", "待って", goes nowhere: the reading just stops.

A cough, a door, "mm-hmm" or Flow's own voice doesn't stop a reading.
**Esc** stops it at once.

On the Mac, with flow-listen 0.1.1 or later and the system's default
microphone, this works on the speakers too: flow-listen plays Flow's
voice itself through the Mac's voice processing, as FaceTime does, which
takes it out of what the microphone hears and turns steady background
noise down.

Elsewhere, use **headphones**. Through the speakers Flow hears itself, and
can't make you out under its own voice. Once it has noticed, a toast says
so, naming the speakers, and until you next turn voice mode on it listens
there once it's done reading: wait for the end, or press Esc to stop it at
once, then speak. **Speak to interrupt** turns speaking over a reading off.

### A TV, or others talking

Whisper hears every voice in the room, a TV's too. Settings' **Listen**
tells Flow what's meant for it:
- **Always**, at first: everything you say.
- **Only my voice**: only what's said in your own voice. The TV, and
  anyone else, is left unheard, and only your voice stops a reading.
  See below.
- **When called by name**: only what begins with "Flow": "Flow, what's
  in my home folder?", "Hey Flow, run the tests." Say "Flow" alone and
  what you say next, within 10 seconds, needs no name. A card is answered
  "Flow, yes" or "Flow, no". Only Flow's name stops a reading, so neither
  a TV nor Flow's own voice through the speakers does.
- **While a key is held**: Flow listens only while you hold **Hold to
  Talk**'s key, which you give it in Settings' **Keys**. Pressing it also
  stops any reading, so it works on speakers too.

### Only my voice

Whisper writes down what's said, not who said it, so flow-listen tells
voices apart with a second, small model: WeSpeaker's CAM++, 29 MB from
Hugging Face. The first time Listen is **Only my voice**, the strip asks
to fetch it (**Fetch**, or **Not now**, which turns voice mode off).

Then Flow learns your voice: the strip shows four sentences, and you
read each aloud in turn. One that's too short, or doesn't sound like the
ones before, is asked for again. What Flow keeps is a voiceprint, numbers
that say what your voice sounds like, as your [voice
profile](#voice-profiles), named Me until you rename it, in
`voice-profiles.json` beside config.toml, readable by you alone and never
sent anywhere. (A voice Flow learned before profiles, in
`voiceprint.json`, becomes that first profile by itself.)

From then on each thing said is weighed against the voice profile in
use. A voice that isn't its is asked about (below), or, with **Ask who's
speaking** off, left, the strip saying so for a moment. Speaking over a
reading stops it about a second in, once Flow has heard it's you; a
word too short for that ("stop") stops it when you finish. A word or
two is harder to tell than a sentence, so a short "yes" may need saying
again.

**Voice match** says how like the voice in use a turn must sound: higher
leaves more of the TV out, but may leave you out too when you're far
from the microphone or have a cold.

### Voice profiles

![Settings' Voice with three voice profiles, one in use, and the hint of the one chosen](../screenshots/settings-voice-profiles.png)

Several people can use Flow by voice, each with a voice profile of their
own: their voice, learned from four sentences, and the voices replies are
read in, the languages heard, **Send after** and **Read replies aloud** as
they like them. Settings' **Voice profiles** adds one: **Add a voice…**
asks for a name (other spellings after a comma, "Aki, アキ", for a name
Whisper writes another way), then the person reads four sentences aloud,
or says anything for a few seconds each, since Flow learns the voice,
not the words. The new profile is then the one in use. Each profile's row
has **Use**, **Learn again**, **Rename…** and **Forget** (pressed twice).
While a profile is in use, the settings it keeps are its own: change the
English voice, and it's that person's English voice.

**Switching by voice:** say "this is Sam", "it's Sam" or "switch to Sam"
("Flow, this is Sam" when Listen is When called by name; "サムです" in
Japanese). Flow asks Sam to say a phrase back ("Sam, please say: Seven
blue lanterns drift down the river.") and switches only where the phrase
is said in Sam's voice, more like Sam's than anyone else's. Then it says
hello in Sam's reading voice. A TV saying "this is Sam" switches nothing,
since the phrase isn't said, and someone else saying it is told it didn't
sound like Sam. "Switch profiles", with no name, switches to whoever says
the phrase. While a card waits, a switch waits for its answer.

**Who's speaking?** With Only my voice on, a voice that isn't the profile
in use's isn't simply left: Flow asks.
- Where it sounds like another profile's: "You sound like Aki. Is this
  Aki speaking?" A yes in Aki's voice switches to Aki at once.
- Otherwise: "The last person speaking doesn't sound like Sam. Who is
  speaking?" Answer with a name ("it's Aki"), which then takes the
  phrase as a switch does; or "it's me", and if your voice has only
  changed (a cold, another microphone), saying the phrase confirms it's
  you, and Flow learns that sound of your voice for next time; or
  "nobody", "that's the TV", which stops Flow asking about other voices
  until voice mode next comes on. A name Flow has no profile for is
  told where profiles are added.
- What was said waits for the answer, and goes in as that person's
  message once it's settled. No answer in 20 seconds, and it's dropped,
  and Flow doesn't ask again for five minutes.
- **Ask who's speaking**, in Settings, turns the asking off.

**Not a lock.** A voice profile is a convenience, like a name on a mug,
not a lock: Flow hearing that a voice sounds like Sam's doesn't prove
it's Sam, and a recording of Sam, or someone whose voice is like Sam's,
can pass. So a profile only chooses how Flow reads to you and listens to
you. It unlocks nothing: no approvals voice mode doesn't already allow,
no API keys, no settings outside Voice, and no files, memory or
conversation of its own. Every profile shares the conversation, the
assistant's memory and your instructions. With Only my voice, only the
profile in use's voice answers a card.

### Another voice

Ask the assistant: "can you change your voice?", "could you sound like a
man?", "a British voice, please". It picks one of flow-say's voices that
fits, and says a line in it; the replies after are read in it too. Asked
in Japanese, it changes the Japanese voice.

Flow reads a reply in the voice set for the language it's written in:
English, Japanese, Chinese, French, Spanish, Italian, Portuguese or
Hindi. Any voice can be set for any of them, and reads it the way it
reads its own language: ask for Siwis, flow-say's French voice, and the
assistant's English replies come in English with a French accent (and
numbers in French). Ask for replies in French and it answers in French,
read in the French voice. Settings' **English voice**, **Japanese
voice** and the others show the voice in use for each and change it by
hand, every voice in each, its language's own first; English's first
choice is flow-say's own, the voice flow-say keeps for you.

Voices can be **mixed** too: "mix Heart and Siwis", "60% George and 40%
Bella". The assistant mixes two to four of them, each with its share, and
the voice you hear is between them, reading the way the first in the mix
reads. Settings shows a mix as the last choice of its row
("Mix: af_heart 60% + ff_siwis 40%"); choosing another voice there
replaces it.

## Approving by voice

When one of the assistant's cards waits for you, Flow reads it out, then
asks in its own words: "May I run it?" for a command, "May I use *tool*
from *server*?" for an MCP server's tool. Say yes or no:
- **yes:** yes, yeah, sure, okay, go ahead, run it, do it, sounds good,
  "yes, run it", "yeah, go ahead and run it", はい, お願いします, どうぞ,
  実行して;
- **no:** no, nope, skip, stop, cancel, don't, not now, "no, don't run
  it", いいえ, いや, やめて, キャンセル.

Your answer must be only that, in English or Japanese, whatever Flow's
language: "yes, and then delete the rest" or "run it in the other
folder" is no answer. A no skips the card, as Skip does. You needn't wait
for the question to end: with **Speak to interrupt** on, say yes or no as
soon as you know, and Flow stops asking once it has heard you. On
speakers where Flow hears itself, answer once the question's been read.
For a high-risk card a yes said over the question is its
first yes: Flow then asks "Are you really sure?", and the second yes counts
only once that's been said in full.

**High risk is asked twice.** For a command Flow rates high risk, a plan
to work on its own, and anything asked while it works on its own, Flow
says why and asks "Are you sure?", then "Are you really sure?", and only
two yeses, each its own answer, run it.

![A high-risk command's card waiting, the strip asking "Are you really sure? Say yes or no."](../screenshots/voice-approve.png)

If Flow hears anything else, or nothing for 20 seconds, it says once
"Please say yes or no, or use the card", then leaves the card to you. Keys
and clicks work all the while. The card notes that it was approved by
voice, and so does the assistant's journal.

Never answered by voice: an MCP server's questions, an outside app's card,
a password a command waits for, and Settings. **Approve by voice** in
Settings' **Voice** turns it off.

## Dictation

- **`/dictate`** hears one turn and puts the words at the input's caret,
  never sending them.
- **Its key, held,** does the same for as long as it's held: set one in
  Settings' **Keys** (it has none at first). Let go during a sentence, and
  that sentence still goes in.

Either works with voice mode off too, as long as the assistant isn't at
work and Flow isn't speaking.

## When it stops by itself

Voice mode stops, and a note says why, when:
- Flow is put away (the hotkey, or **Hide**) or minimized;
- the screen locks (on Linux, where the desktop tells the system so, as
  GNOME's and KDE's lock screens do);
- nobody has spoken for as long as **Stop after** says, where you've set
  it (it's Off at first: voice mode listens until you turn Talk off);
- the microphone fails, or flow-listen ends.

**On the Mac**, a no to macOS's question isn't an error: the microphone
then gives only silence, and Flow says so. System Settings → Privacy &
Security → Microphone lets Flow use it; macOS then asks to reopen Flow.
**On Windows**, the same silence may be Windows' privacy setting "Let
desktop apps access your microphone". A muted or virtual microphone gives
it too: Settings' **Microphone** picks another.

Voice mode isn't available in a Flow running as administrator, in a
window the `flow` command opened, or in snapshots and recordings.

## Settings

Settings' **Voice** section, after the Assistant's (`[voice]` in
[config.toml](configuration.md)):

| Setting | Key | What it does |
| --- | --- | --- |
| Send after | `voice.send_after` | Seconds after you stop speaking that your words go: 1, 1.5 (at first), 2 or 3, or 0 to wait for Enter. |
| Approve by voice | `voice.approve` | A spoken yes or no answers a card. On at first. |
| Stop after | `voice.idle` | Seconds with nobody speaking before voice mode stops: 0 (Off, at first: never), 60, 120, 300 or 600. |
| Languages heard | `voice.languages` | `auto` (Flow's language and the system's), `en`, `ja`, `en,ja`, or `any`. Whisper chooses among them, so a few words of Japanese aren't heard as Korean; `any` lets it choose among every language it knows, for speaking French, say, and hears a short English phrase as another language more often. |
| Model | `voice.model` | `large-v3-turbo` (574 MB), or `small` (264 MB), quicker on a slow computer and less accurate. |
| Microphone | `voice.microphone` | A microphone by its name, as `flow-listen --devices` lists them; empty, the system's default. |
| Read replies aloud | `voice.read_aloud` | On at first. |
| Listen | `voice.listen` | `always` (at first), `mine` (only turns in your own voice), `name` (only turns that begin with "Flow"), or `key` (only while Hold to Talk's key is held). |
| Voice profiles | (`voice-profiles.json`) | Each person's voice and the settings they keep: Add a voice…, and each profile's Use, Learn again, Rename… and Forget (pressed twice). |
| Voice match | `voice.match_at` | Shown for Only my voice: how alike a turn must be to the voice in use, in percent, from 25 to 70; 40 at first. |
| Ask who's speaking | `voice.ask_who` | Shown for Only my voice: a voice that isn't the profile in use's is asked about. On at first. |
| Speak to interrupt | `voice.interrupt` | What you say while a reply's read stops it, once Flow has made out your words, and a card's question can be answered as it's asked (needs headphones). On at first. |
| English voice | `voice.english` | The voice a reply in English is read in: empty (at first) for flow-say's own, else any of flow-say's voices (`af_heart`, `bm_george`, `ff_siwis`, …; `flow-say -v '?'` lists them), another language's reading English with its accent. The assistant changes it when you ask. |
| Chinese, French, Spanish, Italian, Portuguese, Hindi voice | `voice.chinese`, `voice.french`, `voice.spanish`, `voice.italian`, `voice.portuguese`, `voice.hindi` | The voice a reply in that language is read in (`zf_xiaoxiao`, `ff_siwis`, `ef_dora`, `if_sara`, `pf_dora`, `hf_alpha` at first), any of flow-say's. |
| Japanese voice | `voice.japanese` | `jf_alpha` (at first), `jf_gongitsune`, `jf_nezumi`, `jf_tebukuro` or `jm_kumo`. |

Programs in a tab can't change any of these: `flow-settings` doesn't see
`[voice]`, so nothing printed in a tab can turn your microphone on or
approving by voice off. The assistant itself can read them all, so it
can tell you how voice mode is set, and change only Send after, Read
replies aloud, Speak to interrupt and Stop after, none of which can open
the microphone, and Listen only to hear less: from Always to Only my
voice, When called by name or While a key is held, never back to Always,
which is yours to do in Settings. In guide mode it asks you first, aloud
in voice mode. When it keeps hearing what looks like a TV or other people,
it offers to listen to your voice alone.
Outside apps see none of them.

## What the assistant knows

While voice mode is on, the assistant is told so, and how it's set:
what it hears, when your words are sent, whether replies are read and
can be spoken over, and its voices. Each message you spoke (or dictated)
says so to it, so it knows which were heard rather than typed, and that a
name or a number may have been misheard. With a voice profile in use,
it's told whose, and each spoken message names it, as a guess from a
voice that changes nothing anyone may do.

## What to keep in mind

Unless Listen is Only my voice, a voice in the room, a video or a call,
is heard as yours; with it, a voice much like yours, or a recording of
you, still may be, and the same is true of a voice profile's match. What's heard
shows before it's sent, cards are read aloud before a yes counts, and high
risk needs two; headphones keep flow-say's voice and others out of the
microphone. Whisper mishears names, numbers and codes most of all, so
look at what's in the input before it goes, or keep it with a key and
correct it.

**AirPods and other Bluetooth headphones** switch to a phone call's sound
while their microphone is open, and cut what's playing for a moment as
they switch. Flow waits for the microphone before it reads, so no words
are lost, but a reply may begin a moment later. For the headphones' full
sound throughout, choose the computer's own microphone in Settings'
**Microphone**: speaking over Flow still works, since the headphones
keep Flow's voice out of it.
