# tinyasr-mic

A command that listens to your microphone until you press ctrl+c, then prints what you said. It works offline, with the speech recognition of [tinyasr](https://github.com/dkaraush/tinyasr), on Linux, macOS and Windows.

This is an unofficial project: the authors of tinyasr did not make it.

## Install

On Linux and macOS:

```sh
curl -fsSL https://raw.githubusercontent.com/henomis/tinyasr-mic/main/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/henomis/tinyasr-mic/main/install.ps1 | iex
```

The script downloads the latest [release](https://github.com/henomis/tinyasr-mic/releases), checks it against the checksums of the release and puts `tinyasr-mic` in `~/.local/bin`, or in `%LOCALAPPDATA%\Programs\tinyasr-mic` on Windows. If that directory is not on your PATH, it tells you how to add it.

To install another release, name it. On Linux and macOS, end the command with `| TINYASR_MIC_VERSION=v0.1.0 sh`. In PowerShell, first run `$env:TINYASR_MIC_VERSION = 'v0.1.0'`. In the same way, `TINYASR_MIC_INSTALL_DIR` picks another directory.

Then get the models of the languages you speak. Only this command uses the network:

```sh
tinyasr-mic setup en it
```

It downloads them from the [models of tinyasr](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models), on GitHub, and puts them in this directory:

| System | Models |
| --- | --- |
| Linux | `~/.local/share/tinyasr-mic`, or `tinyasr-mic` in `$XDG_DATA_HOME` |
| macOS | `~/Library/Application Support/tinyasr-mic` |
| Windows | `%LOCALAPPDATA%\tinyasr-mic` |

`TINYASR_MIC_HOME` picks another directory, for `setup` and for every dictation.

## Use

Start it, speak, and press ctrl+c. For example, with our Italian test clip:

```console
$ tinyasr-mic it
^CNon appena usciti dalla corrente, tornare a nuoto non risulterà più difficile del normale.
```

If it heard nothing, it prints nothing.

| Command | What it does |
| --- | --- |
| `tinyasr-mic setup LANG...` | Downloads the models of these languages |
| `tinyasr-mic devices` | Lists the microphones and marks the default one |
| `tinyasr-mic [LANG...]` | Listens, then prints the text |
| `--device NAME` | Listens to this microphone, with a name from `devices` |
| `--max-seconds N` | Stops listening after N seconds, 600 unless you say otherwise |

`tinyasr-mic --help` lists every language code.

## Languages

- **One language**, `tinyasr-mic it`: nothing to detect. This is the safest choice.
- **Several**, `tinyasr-mic en it`: it detects which of them you speak, from the first 5 seconds of speech, or from all of it if you say less. With less, the text comes about half a second later than with one language, on the PC we tried.
- **None**, `tinyasr-mic`: it detects among all the languages of the models you have. A model often knows more than the one you asked for: the one for English also knows Russian and Ukrainian.

A dictation is in one language only: do not mix them. If English is one of the languages and the detector is not sure, it uses English. A short phrase may be taken for another language: when that happens, name only the one you speak.

## From another program

A program can run it and read the text. [cicoria](https://github.com/henomis/cicoria), for example, takes it in its config:

```toml
dictate_command = ["tinyasr-mic", "en", "it"]
```

- To stop listening, send SIGINT, to the process or to its whole group. It transcribes what is left, prints the text and exits with 0. SIGTERM, SIGHUP and the time limit do the same.
- Windows has no SIGINT: send ctrl+c or ctrl+break to its console.
- stdout has only the text, on one line. If nothing was heard, stdout and stderr are empty and the exit code is 0.
- An error exits with 1, and the last line of stderr says what to do. If the microphone fails midway, what was heard is still printed.
- It starts no other process.

## Good to know

- **Linux:** it needs glibc 2.35 or later and ALSA's library, `libasound.so.2`, which desktops usually have. PipeWire and PulseAudio work through it. `devices` shows the names ALSA gives, and there are many: try the default first.
- **macOS:** it needs version 14.2 or later. macOS asks for permission to use the microphone for the terminal or editor that runs the command. If you refuse, it hears only silence and prints nothing: allow it in the privacy settings.
- **Windows:** the release is for x86_64.
- The binaries are not signed: the system may warn you about them.

## What has been tried

- **Live speech: not yet, on any system.** On one Linux PC, the microphone opens and stops without errors, and a clip played into the audio input through PipeWire was transcribed right.
- On macOS and Windows no microphone has been tried. On all three systems, every change to the code is built and tested with two recorded clips, in English and in Italian.
- Stopping it with a signal is tested on Linux and macOS, not on Windows.
- Between English and Italian, the detector was right for all 26 voices we tried, with 2 to 5 seconds of speech. Among six languages, it took one Italian clip of 2 seconds for Spanish.
- The other languages have no test here.

If you try it with your voice, tell us [how it went](https://github.com/henomis/tinyasr-mic/issues).

## Remove it

Delete the command, and the [directory of the models](#install).

## Build from source

You need Rust 1.89 or later and, on Linux, the ALSA headers: `libasound2-dev` on Debian and Ubuntu. In a clone of this repo:

```sh
cargo build --release
```

The first build takes a while: cargo downloads the whole history of tinyasr, about 2 GB. The command is then `target/release/tinyasr-mic`. The tests are described in [AGENTS.md](AGENTS.md).

## License and credits

tinyasr-mic is under the [Apache License 2.0](LICENSE).

- [tinyasr](https://github.com/dkaraush/tinyasr), its models and its language detector: Apache License 2.0
- [Silero VAD](https://github.com/snakers4/silero-vad), which finds the speech: MIT
- The Italian test clip is from [FLEURS](https://huggingface.co/datasets/google/fleurs), by Google: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See the [test clips](tests/clips/README.md).
