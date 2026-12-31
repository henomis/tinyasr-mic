# AGENTS.md

Rules for any coding agent that works on tinyasr-mic. Use the words of [GLOSSARY.md](GLOSSARY.md).

## What it is

A small Rust command that listens to the microphone until it is interrupted, then prints what was said. Speech recognition is [tinyasr](https://github.com/dkaraush/tinyasr), and only tinyasr. Its first caller is the `dictate_command` of [cicoria](https://github.com/henomis/cicoria), but nothing in it is specific to cicoria.

## Commands

- `tinyasr-mic setup LANG...` gets the models of the languages, the detector and the voice detection. Only this command uses the network.
- `tinyasr-mic [--device NAME] [--max-seconds N] [LANG...]` is a dictation. The languages are the candidate languages; with none, those of every installed model. The limit is 600 seconds unless given.
- `tinyasr-mic devices` lists the microphones.
- `--help` and `--version`.

There is no config file.

## The contract with the caller

- An interrupt (SIGINT, ctrl+c) means "stop listening", not "abort": transcribe what is left, print the text, exit 0. SIGTERM, SIGHUP and the time limit do the same. The interrupt handler is set up before anything slow.
- The interrupt may come to the whole process group. No child process is started.
- The microphone opens before the models are loaded, so the first words are kept. What must fail (an unknown language, a missing model) fails before it opens.
- What the microphone still holds at the interrupt is part of the dictation.
- stdout carries the text only: one line, ended by a newline.
- Nothing heard: nothing on stdout, nothing on stderr, exit 0.
- stderr is empty unless there is an error of ours. A caller shows its last line, so the audio libraries under us must not write there (ALSA, PipeWire and JACK do), and that last line must make sense alone and say what to do.
- An error exits with 1. If the microphone fails midway, what was heard is still printed, then the error.

## Languages

- tinyasr recognizes in exactly one language and never guesses it. With several candidates the detector chooses, from the first seconds of speech, or from all of it if the dictation is shorter. Then the dictation is transcribed from its beginning.
- The detector's best guess is used, unless English is a candidate and the guess is less than twice as likely as English, or no speech was found: then English is used. Without English and without speech, the first candidate is used. It is never an error.
- Several models know English. `en-ru-uk` is the one to get and to prefer; another installed model that knows it is good enough.

## Code

- tinyasr is a git dependency pinned to a commit, never copied here. It must be `ded454f` or later: before that, and on crates.io, it is GPL.
- No C code and no `unsafe` of our own.
- The same code records on Linux, macOS and Windows.
- Mark a known limit of a simple solution with a comment: `shortcut: <the limit>, <when to upgrade>`.

## Tests

- `TINYASR_MIC_CLIP=file` takes the place of the microphone: raw 16 kHz mono s16le, then silence until the interrupt.
- `cargo test` needs no model, no network and no microphone. Tests that need models are `#[ignore]`: run `cargo run --release -- setup en it`, then `cargo test --release -- --include-ignored`.
- Before a commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and the tests.

## User-facing text

Plain, short English sentences that say what the user sees and does. When a flag or a behaviour changes, change `--help`, the README and the website (`web/index.html`) together.
