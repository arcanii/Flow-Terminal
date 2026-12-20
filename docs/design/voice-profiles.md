# Voice profiles: several people using Flow by voice

Agreed with the user on 2026-12-20 and built that day: points 2 to 5 of
"To settle" (at the end) as recommended, and point 1 as the user changed
it, a voice that isn't the profile in use's asked about ("Another voice:
who's speaking?"), not only left. It builds on voice mode
(`docs/design/voice-mode.md`), above all its "Only my voice", "A TV,
or others talking", "What the assistant is told" and "Turning it off by
voice".

Asked for by the user on 2026-12-20: several people can use Flow by
voice. One of them says who they are ("this is Sam"), Flow asks them to
say a few words and checks their voice against that person's profile,
and where it matches, Flow takes up that person's profile: the voices
replies are read in, the languages heard, and the like. Each person
(here Sam, Aki and Robin, made-up names) has a profile of their own.

Today Flow knows one voice, `voiceprint.json` (`voice::Voiceprint`),
learned from four sentences and used only by Listen's Only my voice.
Profiles make that one voice one of several. The user's existing voice
is kept as the first profile.

## Not a lock

Put plainly, as the help and the manual put it too:

> A voice profile is a convenience, like a name on a mug, not a lock.
> Flow hearing that a voice sounds like Sam's doesn't prove it's Sam: a
> recording of Sam, or someone whose voice is like Sam's, can pass. So a
> profile only chooses how Flow reads to you and listens to you. It
> unlocks nothing: no approvals voice mode doesn't already allow, no API
> keys, no settings outside Voice, and no files, memory or conversation
> of its own.

What follows keeps to that:
- **What a profile holds** is only what changes how Flow sounds and
  hears: reading voices, languages heard, pacing. Approving by voice,
  Listen, Voice match, the microphone and the model stay the computer's,
  shared by every profile.
- **Switching** needs no more than the person at the keyboard could do
  in Settings. Settings can switch without a voice check, because the
  check guards nothing a keyboard can't already reach. The spoken check
  is there so a TV saying "this is Sam" doesn't switch, and so Only my
  voice then listens for the right person.
- **The assistant is told** who it's likely speaking with, and that this
  is a guess from a voice, never proof (below).
- **`docs/design/untrusted-output.md`** gets a line: a profile's match
  is taken as far as it sounds like that person, and unlocks nothing.

## Switching by voice

An explicit switch that Flow catches itself, as it catches
`voice::ends_voice`, rather than recognizing each turn's speaker
automatically (see "Or automatically" below for why not, and what of it
is kept).

- **Asked for** by a whole turn that's nothing but asking to switch
  (`profiles::switch_asked`, matched whole as `ends_voice` is, so "this is
  Sam's code, can you fix it" isn't):
  - "this is Sam", "it's Sam", "Sam here", "switch to Sam", "switch to
    Sam's voice", "switch to Sam's profile"; Japanese "サムです",
    "サムに切り替えて", "サムのプロフィールに切り替えて";
  - or with no name: "switch profiles", "switch voice profile", "change
    profile"; "プロフィールを切り替えて". Not "who's speaking", which
    is Flow's own question (below) and may come back from the speakers.
  - Where Listen is by name, after Flow's name ("Flow, this is Sam"),
    as `ends_voice` is.
- **The name** must be close to one of the profiles' names, or the
  phrase isn't a switch. Otherwise ordinary speech would start one:
  "this is great", or "そうです", which is "<name>です" in form. Close
  means case and accents aside, or one letter off in a name of up to
  five letters and two in a longer one (`profiles::name_apart`). That's
  generous because Whisper spells names its own way ("Robyn" for
  Robin). Loose matching is safe, since the voice decides, not the name.
  A profile may be **also heard as** other spellings (its Rename box
  takes them after a comma: "Aki, アキ"), for a name Whisper writes in
  another script.
- **Heard whatever the voice:** a switch is caught before Only my voice
  drops a turn that isn't the active profile's voice (`App::on_voice`'s
  `Heard`, before `voice_is_mine`). Sam must be able to switch while
  Robin's profile is in use. Nothing follows from it but the check
  below.
- **The check:** Flow says, and the strip shows, "Sam, please say:
  “Seven blue lanterns drift down the river.”". The phrase is picked at
  random from `voice.switch.phrases` in the interface's language, about
  two seconds long, so its voiceprint is sure (`LEARN_LEAST`'s 1.5 s).
  The next turn (`Voice::switching`, a `Switching`, as `Learning` is; heard only once its prompt is read in full, since the phrase said back over it would be taken for Flow's own voice)
  goes to `App::voice_switched`, never the input. It counts where:
  - its words are the phrase's, near enough (`profiles::said_phrase`: three
    quarters of the phrase's words, Chinese and Japanese compared in
    pairs as `echo_of` does), so the TV going on meanwhile isn't taken
    for it;
  - its voiceprint is likest the named profile's of all the profiles,
    at least `SWITCH_AT` (60 %) like it, and `SWITCH_AHEAD` (10 points)
    ahead of the next likest (`profiles::switch_to`). With no name, the
    likest profile that clears both is taken. Reconfirming the profile
    already in use (below) takes Voice match's bar in place of
    `SWITCH_AT`, the bar the turn it's about missed.
  Measured on 2026-12-19, a voice's sentence against its other
  sentences scored 0.83 to 0.94 and another voice's at most 0.35, so
  60 % lets the right person through with room to spare. The margin
  keeps two alike voices (flow-say's Bella and Heart, 0.72) from being
  taken for each other: there Flow says it can't tell them apart and
  keeps the profile in use.
- **Matched:** the profile is taken up (below), and Flow says "Hello,
  Sam." in Sam's reading voice.
- **Not matched:** words that aren't the phrase are passed over (but
  for the profile in use's own voice, outside Only my voice any, heard
  as any turn is, so nothing the person in use says meanwhile is lost),
  and Flow waits for it until `ANSWER_WAIT` (20 s) has passed, then says
  nothing's changed. Two tries in the phrase's words but not in Sam's
  voice end it: "That didn't sound like Sam's voice." Nothing else
  changes.
- **Not while a card waits:** a switch asked then is no answer, and
  Flow says "Answer the card first." The card's question is asked in
  the voice of the profile in use when it came, and answered by it.
- **The voice model** is needed for the check. Where flow-listen has
  none (Listen never asked for it), the strip asks for it as Only my
  voice does ("Fetch", "Not now"); outside Only my voice, Not now gives
  the switch (or a profile being learned) up and leaves voice mode on.
  The listen for the phrase asks for `voices` in any Listen mode.

### Or automatically

Each turn's voiceprint could be weighed against every profile, and the
profile switched to whoever's likest. Not chosen as how it works,
because:
- **A short turn is less sure:** a one-second "yes" scored 0.60 to 0.81
  against its speaker's sentences. Two alike voices in a household would
  flip back and forth.
- **The reading voice would change** from one reply to the next as
  people speak over each other, and so would the languages heard, which
  are set for the next turn before anyone has spoken it.
- **A switch said aloud** is plain to everyone in the room. One made
  silently is easy to miss.

What's kept of it is the next part: a voice that isn't the profile in
use's is weighed against the others, but Flow asks before it changes
anything.

## Another voice: who's speaking?

Asked for by the user on 2026-12-20, in place of leaving it silently.
In Only my voice, a turn whose voice isn't the profile in use's is no
longer only dropped: Flow asks who's speaking, and the answer settles
whose turn it was. Today it's left, with "Left a voice that isn't
yours." in the strip. In Always, by name and while a key is held, no
voice is weighed, so nothing is asked there; the switch above works in
every mode.

- **Flow asks, in its own words** (`voice.who.*`), not the assistant.
  The turn's words aren't anyone's message until someone has said whose
  they are, and a TV's words must never reach the model as one. To the
  person listening it's the same voice, the profile in use's reading
  voice, as a card's question is.
- **The words wait:** the turn that was left (`Voice::unclaimed`: its
  words and voiceprint) waits until it's settled whose it is. A second
  turn left meanwhile adds its words to it. They're shown nowhere until
  then.
- **Which question** (`profiles::sounds_like`):
  - where the turn's voice is another profile's, by the switch's bar
    (`SWITCH_AT`, `SWITCH_AHEAD`): "You sound like Aki. Is this Aki
    speaking?";
  - otherwise: "The last person speaking doesn't sound like Sam. Who is
    speaking?".
  It's said once Flow is quiet: after the piece being read, never over
  a card. While a card waits, a turn left is dropped as now, and nothing
  is asked.
- **The answer** is heard in any voice (a turn's listen with voices, to
  `App::voice_who_heard`), never the input, and read by `profiles::who_answer`:
  - **Yes, in Aki's voice** (Voice match's bar against Aki's profile), to
    "Is this Aki speaking?": Aki's profile is taken up at once, with no
    phrase, since two turns have now sounded like Aki. Flow says "Hello,
    Aki.", and the words that waited go into the input as Aki's turn. A
    yes in another voice gets the phrase check for Aki.
  - **No**, to "Is this Aki speaking?": "Who is speaking?" is asked
    once.
  - **The name in use**, or "me", "it's me", "still me" (Sam's, here):
    the reconfirm. Sam is asked for the phrase, which must be Sam's at
    Voice match's bar. Passed, the words that waited go in as Sam's turn
    and Sam's profile is adjusted (below). Failed twice: "That still
    doesn't sound like Sam. If your voice has changed, Learn again in
    Settings, under Voice, learns it afresh." The words are dropped.
  - **Another profile's name**: the phrase check at the switch's bar, as
    "this is Aki" gets. Passed, Aki's profile is taken up and the words
    go in as Aki's.
  - **A name with no profile** ("this is Robin", where Robin has none):
    "I don't know Robin's voice yet. Voice profiles are added in
    Settings, under Voice." The words are dropped. A new voice is
    learned in Settings alone (point 4).
  - **Nobody**: "nobody", "no one", "that's the TV", "the TV", "ignore
    it", "never mind"; "誰でもない", "テレビ", "気にしないで". The words
    are dropped, and no voice that isn't a profile's is asked about
    again until voice mode next comes on (`WhoAsks::nobody`). A
    profile's voice still gets "Is this Aki speaking?".
  - **No answer** within `ANSWER_WAIT` (20 s): the words are dropped,
    and a voice that isn't a profile's isn't asked about again for
    `ASK_AGAIN_AFTER` (5 minutes).
  - **Anything else** ("what?"): asked once more, then taken as no
    answer; but in the profile in use's voice, it's that person going
    on, heard as any turn is, and Flow stops waiting.
- **A TV, then:** the first time it speaks, Flow asks; "that's the TV"
  quiets it for as long as voice mode stays on, and saying nothing
  quiets it for five minutes. **Ask who's speaking** (`voice.ask_who`,
  on at first, shown for Only my voice) turns the asking off, so other
  voices are left silently as today. It's the computer's, not a
  profile's.
- **Flow's own voice isn't asked about.** Where nothing cancels it
  (Windows; the Mac where flow-listen doesn't play), a reading's last
  words come back from the speakers as a voice that isn't the profile's.
  What's heard is taken past them first, as a turn is
  (`voice_past_echo`, `without_echo`), and a turn that was only Flow's
  own is dropped as before, unasked.
- **Adjusted:** a voice reconfirmed with the phrase was surely the
  person's. The voiceprints of the turn that missed and of the phrase
  are added to the profile's (`Profile::later`, at most `LATER_KEPT`, 8,
  the oldest going first, the four learned always kept), and the
  likeness is to the mean of them all. So a voice that has changed (a
  cold, another microphone, across the room) is heard the next time.
  Learn again in Settings starts the profile afresh, the later ones
  gone too.
- **The assistant is told** nothing of the asking: only the turn that's
  settled reaches it, as the speaker's message.

## What a profile holds

`voice-profiles.json` beside config.toml (`core/src/voice/profiles.rs`, `Profiles`), 0600,
written whole then renamed into place, as `keep_voiceprint` writes. It
lists each profile and names the one in use:

- **Its name**, typed in Settings (at most 40 characters, unique case
  aside), and its "also heard as" spellings.
- **Its voiceprint**: the four sentences' voiceprints and the model that
  made them, as `voice::Voiceprint` is today, and the later ones added
  as a reconfirmed voice is adjusted (`later`, above).
- **Its voice settings**, `profiles::PROFILE_KEYS`:
  - the reading voices: `voice.english`, `japanese`, `chinese`, `french`,
    `spanish`, `italian`, `portuguese`, `hindi`, mixes included;
  - `voice.languages`, the languages heard;
  - `voice.send_after` and `voice.read_aloud`, how a person likes to
    talk;
  - not Listen, Voice match, Approve by voice, Speak to interrupt (which
    depends on the room and the headphones), the microphone, the model
    or Stop after, which stay the computer's.
- **Worn as a theme is:** `[voice]` in config.toml holds the settings in
  force, which everything reads as now: Settings' rows,
  `voice::settings_told`, `reading_voice`, the assistant's
  `flow_settings` and `change_voice`. Taking up a profile first keeps
  `[voice]`'s `PROFILE_KEYS` into the profile being left, then puts the
  new one's on `[voice]` and saves (`Profiles::wear`, pure). A
  change made while a profile is in use, in Settings, by
  `change_voice` or by the assistant's `flow_settings`, is Sam's, kept
  into Sam's profile at the next switch, when Settings closes and when
  Flow quits (`Profiles::keep`, from `App::save_config`). So no setting is read from two
  places, and none of today's code needs to know about profiles.
- **The profile in use** is kept, so Flow starts with the profile used
  last, for a computer one person uses most. Settings and the strip say
  which it is.
- **At most `MOST_PROFILES`**, 8.
- **Shared by every profile:** the conversation (a switch mid-conversation
  carries on with it), the assistant's memory (`assistant-memory.txt`,
  the journal), the user's instructions and skills, the API keys and
  every other setting. One Flow is one computer user's account.
  Agreed: the assistant is told who it's speaking with (below), and
  each person's own memory or instructions are left for later, if
  they're wanted.

### The voice there is today

- **Kept as the first profile:** at the first start with profiles, a
  `voiceprint.json` and no `voice-profiles.json` become one profile, with
  `[voice]`'s settings as they are. It's named "Me" (`voice.profile.me`,
  "自分" in Japanese) until it's renamed, so "this is me" switches back
  to it.
- **voiceprint.json is left where it is**, for a Flow before profiles
  that's run again. Forgetting the first profile deletes it too.
- **None learned:** no profiles, and Flow works exactly as today. The
  first voice learned, by Only my voice or by Add, is the first profile.

## Only my voice, with profiles

- **Listen's "mine"** hears the profile in use's voice alone, weighed as
  now (`voice_is_mine`, the profile in use's voiceprint, `voice.match_at`).
  Another voice is asked about, as "Another voice: who's speaking?"
  says. Settings still calls it **Only my voice**, which each person
  reads as their own.
- **With no profile yet**, choosing it learns the first, as it learns
  the voice now (`Learning`).
- **Learning isn't only for "mine" now:** Add learns a profile in any
  Listen mode (today `tend_voice` drops a `Learning` outside "mine").
- **Cards:** agreed, in Only my voice only the profile in use's
  voice answers a card, as only the user's does now. In Always, by name
  and while a key is held, cards are answered as now, by any voice
  heard: profiles don't change who may answer, only what's heard.

## Adding, renaming and forgetting

Agreed: by Settings alone, at the keyboard, as Settings is never
answered by voice. Adding by voice ("new voice profile Aki") is left for
later. Anyone in the room could start it, and with Only my voice, a
profile added that way is someone new heard.

- **Add a voice…** (`SettingId::VoiceProfileAdd`) asks for a name in a
  box, as Save as theme… does (`settings::Naming`, `Named::VoiceProfile`).
  Then Settings closes, voice mode comes on, and the person reads four
  sentences, as `Learning` is today (`voice.learn.1` to `.4`, in Flow's
  language). Flow learns the voice, not the words, so a person who'd
  rather speak their own language may say anything for a few seconds
  each; the strip says so. Learned, it's saved and becomes the profile
  in use, starting from the settings in force.
- **A voice like another's:** where the new profile's voice is within
  `SWITCH_AHEAD` of another's (`profiles::alike_profile`), a toast says
  Flow may mix them up, so the person knows before switching fails.
- **Each profile's row** (`SettingId::VoiceProfile(i)`): its name, "in
  use" where it is, and buttons for Use (taking it up, no voice check:
  this is the keyboard), Learn again (the old voiceprint kept until the
  new one is), Rename… (the name and its other spellings) and Forget
  (pressed twice). Forgetting the profile in use leaves its settings in
  `[voice]` and takes up none.

## What the assistant is told

- **The prompt's voice settings** (`voice::settings_told`) add who's
  speaking. In Only my voice: "speaking with: Sam, whose voice profile
  matched; that's a guess from a voice, not proof of who it is, so it
  changes nothing they may do". In the other Listen modes: "Sam's voice
  profile is in use; anyone near the microphone is heard too, so a
  message may be someone else's". With no profiles, nothing.
- **Each spoken message's `<voice>` line** names the profile it was
  heard under: `<voice>spoken by Sam (their voice profile matched, which
  isn't proof): …</voice>` in Only my voice, "spoken while Sam's profile
  was in use" otherwise. So who said what stays in the conversation after
  a switch. The name is the user's own words, so it goes in through
  `untrusted::one_line`.
- **A switch** configures the agent again, as a Settings change does,
  and the next message carries the new name.
- **What the prompt says to do with it:** address them by name where
  natural, and answer in the language they speak. Never treat the name
  as permission for anything: Flow asks about tool calls itself, whoever
  is speaking.
- **The assistant can't switch** or add profiles. Switching is Flow's
  alone, by voice or in Settings, and profiles aren't among the
  `flow_settings` keys (`TOLD_MAY_SET` is unchanged). Its
  `change_voice` changes the profile in use's voice, as any change does.

## The strip and the pill

- **The strip** names the profile while there are two or more: "Listening
  to Sam…" in Only my voice, "Listening… (Sam)" otherwise; the phrase to
  say while switching; Flow's question while it asks who's speaking,
  with "Say a name, or “nobody”.", so it's seen as well as heard.
- **The pill** stays as it is: its room is the title bar's.
- **Readers** get the strip as now, a polite live region.

## Settings

In the Voice section, after Listen:

| Row | Where it's kept | What |
| --- | --- | --- |
| Profiles | `voice-profiles.json` | a header row: how many, and which is in use; Add a voice… |
| (each profile) | `voice-profiles.json` | its name, "in use", Use, Learn again, Rename…, Forget (pressed twice) |
| Voice match | `voice.match_at` | as now, shown for Only my voice |
| Ask who's speaking | `voice.ask_who` | on at first, shown for Only my voice |

Today's **Your voice** row becomes the profile rows, which show in any
Listen mode (the Profiles row with "None yet" and Add a voice… before any
is learned), since profiles matter for the reading voices whatever Listen
is. The rows a profile holds (the reading voices,
Languages heard, Send after, Read replies aloud) say in their hint that
they're the profile in use's ("Sam's"), as a theme's sections say "this
tab". `flow-settings` sees none of it, as it sees no `voice`.

## Words, help and the manual

Every string in `en.json` and `ja.json`: `voice.switch.*` (what Flow
says, the phrases), `voice.profile.*`, `settings.voice_profile*`,
`voice.strip.*`'s new lines, the toasts. Help's `Page::Voice` and
`docs/manual/voice.md` get a "Profiles" part with "Not a lock" in the
words above. CLAUDE.md's Voice mode paragraph gets a line.

## Snapshots

`settings-voice-profiles.png`: Settings' Voice with three made-up
profiles, one in use (`App::show_voice`, made-up names, no voiceprints
read).

## Tests

- `voice.rs`: switch phrases caught whole, in English and Japanese, and
  ordinary speech not ("this is great", "そうです"); names matched
  loosely and by their other spellings; the phrase said near enough;
  the profile taken only where it's likest, past `SWITCH_AT` and
  `SWITCH_AHEAD`, or Voice match's bar to reconfirm; alike profiles
  found; which question another voice gets (`sounds_like`); the answers
  read (`who_answer`: yes and no, a name, "me", nobody and the TV, in
  English and Japanese); when Flow asks again, and when it stays quiet;
  the later voiceprints kept to `LATER_KEPT`, the learned four never
  dropped; `wear_profile` and
  `keep_profile` moving `PROFILE_KEYS` alone; `voice-profiles.json` kept
  0600 and read back; `voiceprint.json` taken in as the first profile;
  `settings_told` and the `<voice>` line naming the profile, with a name
  that holds `</voice>` defanged.
- `settings.rs`: the profile rows shown once one's learned, Your voice
  gone; `flow-settings` refused them.
- By hand on the Mac, in a test copy with a scratch HOME: the user's
  voice taken in as the first profile; a second person added; each
  switching by voice, the reading voice and languages following; a TV
  saying "this is …" not switching; one person failing the other's
  check; Only my voice asking who's speaking: another profile's voice
  recognized and taken up with a yes, the person in use reconfirmed, a
  TV quieted with "that's the TV".

## Left for later

- Switching to whoever's speaking without asking, as above.
- Each person's own memory or instructions.
- Adding a profile by voice, and so a new voice learned when it answers
  "who is speaking?".
- A profile's voiceprint brought up to date from turns that matched
  without asking (only reconfirmed ones are added now).

## To settle

The points this design put to the user, and what they said on
2026-12-20:
1. **Switching:** spoken and checked with a phrase, caught by Flow; and,
   the user's change, another voice asked about ("Another voice: who's
   speaking?": a profile's voice recognized and offered, the person in
   use reconfirmed and their profile adjusted, a voice with no profile
   sent to Settings). Agreed as written.
2. **What a profile holds:** the reading voices, Languages heard, Send
   after and Read replies aloud. Each person's own instructions and
   memory are left for later. Agreed.
3. **Cards in Only my voice:** answered by the profile in use's voice
   alone. Agreed.
4. **Adding:** in Settings alone. Agreed.
5. **The first profile's name**, from today's voiceprint: "Me" until
   renamed. Agreed.
