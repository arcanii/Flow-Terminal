# A Homebrew tap

Asked for on 2026-11-27 (backlogged), and started on 2026-11-30 on the
user's word, for 0.1.50: a Homebrew tap of Flow's own, so `brew` installs
Flow on the Mac.

## The tap

- **Its repository:** `arcanii/homebrew-flow`, public, holding
  `Casks/flow-terminal.rb` and a README (made 2026-11-30 with 0.1.50's
  cask).
- **Installing from it** takes three steps on Homebrew 7 (found as
  0.1.50 went out): `brew tap arcanii/flow` (it no longer taps one on
  the fly for `brew install arcanii/flow/flow-terminal`), `brew trust
  --cask arcanii/flow/flow-terminal` (it loads no cask from a tap that
  isn't its own until it's trusted, kept in `~/.homebrew/trust.json`),
  then `brew install --cask arcanii/flow/flow-terminal`.
- **The name** `flow-terminal`, as the .deb's and the AUR's packages are
  named. Homebrew's own casks have none of that name (nor `flow`,
  checked 2026-11-30 at formulae.brew.sh).
- **It's for Flow itself.** Flow's apps and games stay `flowapp`'s.
- Homebrew's own casks (`homebrew/cask`) ask that an app be notable
  before taking one its makers submit, so a tap of our own comes first.

## The cask

Written from `macos/packaging/homebrew/flow-terminal.rb`, whose
`@VERSION@` and `@SHA256@` `macos/scripts/cask.sh` fills:

- `url`: the release's `Flow-<ver>-macos.dmg` under its `v<ver>-macos`
  tag in Flow-releases, its `sha256` the one in the release's
  `SHA256SUMS-macos.txt`, checked against `target/dist`'s DMG where it's
  there. No `verified:`, which Homebrew 7 calls deprecated as it loads
  the cask (`brew style` doesn't), the default check taking its place.
- `livecheck` reads `appcast-macos.xml` (Sparkle's strategy), so
  `brew livecheck` finds a newer release as Flow's own updater does.
- `auto_updates true`: Sparkle updates Flow in place, so `brew upgrade`
  leaves it alone unless asked with `--greedy`, and brew and Sparkle
  don't fight over the bundle.
- `depends_on arch: :arm64` (the release is for Apple silicon alone;
  no Intel build, decided 2026-11-30) and `depends_on :macos`; Homebrew
  itself no longer runs on anything before Big Sur, which `brew style`
  calls a redundant minimum.
- `app "Flow.app"`.
- `zap` (`brew uninstall --zap`) takes away what Flow keeps:
  `~/Library/Application Support/flow-terminal` (its config, history,
  journal and apps), its caches, Sparkle's HTTP storage and WebKit data,
  its preferences and the LaunchAgent a restart's carry-on leaves. The
  API keys in the Keychain stay, and so do games' saves, which are the
  games' own.
- **No `binary` for the `flow` command:** Homebrew's formula `flow`
  (Facebook's type checker) installs a `flow` of its own, and the
  command works in Flow's tabs without it.

## Each Mac release

- `macos/scripts/cask.sh <ver>` writes the cask and the README into a
  checkout of the tap (`target/homebrew/homebrew-flow` unless `--out`),
  and runs `brew style` on it where brew is (its first run installs
  Homebrew's own style gems).
- Pushing it reaches everyone who tapped, so it's done only on the
  user's word, after the release and its appcast are out
  (`macos/RELEASING.md`'s step 8).

## Later

- Homebrew on Linux could install the Linux tarball through a formula;
  Flow's updater would then have to leave that copy to brew, as it
  leaves pacman's to the AUR helper.
