# Flow's Homebrew tap

[Flow](https://github.com/arcanii/Flow-Terminal) is a terminal emulator
with a liquid-glass look and a built-in AI assistant. This tap installs it
on a Mac with Apple silicon, macOS 11 or later. Homebrew asks you to
tap it and to trust its cask, since it isn't one of Homebrew's own:

```bash
brew tap arcanii/flow
brew trust --cask arcanii/flow/flow-terminal
brew install --cask arcanii/flow/flow-terminal
```

Flow updates itself (through Sparkle, with updates signed by Flow's own
key), so `brew upgrade` leaves it alone unless asked with `--greedy`.
`brew uninstall --cask flow-terminal` takes it away, and `--zap` its
settings, history and apps too; an API key you added stays in your
Keychain.

The cask is written by `macos/scripts/cask.sh` in
[arcanii/Flow-Terminal](https://github.com/arcanii/Flow-Terminal) at each
Mac release, from the release's own checksum. Flow's apps and games are
installed with `flowapp`, in Flow's tabs, not through this tap.
