mod detector;
mod dictation;
mod microphone;
mod models;

#[cfg(unix)]
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
#[cfg(unix)]
use std::sync::OnceLock;

const HELP: &str = "\
Listens to the microphone until you press ctrl+c, then prints what you said.

Usage:
  tinyasr-mic setup LANG...    Download the models of these languages
  tinyasr-mic devices          List the microphones
  tinyasr-mic [--device NAME] [--max-seconds N] [LANG...]
                               Listen, then print the text

LANG is a language you may speak. With several, the language you speak is
detected. With none, it may be any language of the models you have.

Options:
  --device NAME      Listen to this microphone
  --max-seconds N    Stop listening after N seconds (default 600)
  --help             Print this help
  --version          Print the version
";

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Version,
    Devices,
    Setup(Vec<String>),
    Dictation {
        device: Option<String>,
        max_seconds: u32,
        langs: Vec<String>,
    },
}

fn parse(args: &[String]) -> Result<Command, String> {
    let mut device = None;
    let mut max_seconds = 600;
    let mut words = Vec::new();
    let mut flag = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or(format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--help" => return Ok(Command::Help),
            "--version" => return Ok(Command::Version),
            "--device" => device = Some(value()?.clone()),
            "--max-seconds" => {
                let n = value()?;
                max_seconds = n.parse().ok().filter(|n| *n > 0).ok_or(format!(
                    "--max-seconds needs a positive whole number, not {n:?}"
                ))?;
            }
            _ if arg.starts_with('-') => {
                return Err(format!("unknown flag {arg:?}: see tinyasr-mic --help"));
            }
            _ => {
                words.push(arg.clone());
                continue;
            }
        }
        flag = Some(arg);
    }
    let command = words.first().map_or("", String::as_str);
    if let ("setup" | "devices", Some(flag)) = (command, flag) {
        return Err(format!("{command} does not take {flag}"));
    }
    match command {
        "setup" if words.len() == 1 => {
            Err("setup needs a language: run tinyasr-mic setup en".into())
        }
        "setup" => Ok(Command::Setup(words.split_off(1))),
        "devices" if words.len() > 1 => {
            Err(format!("devices takes no argument, not {:?}", words[1]))
        }
        "devices" => Ok(Command::Devices),
        _ => Ok(Command::Dictation {
            device,
            max_seconds,
            langs: words,
        }),
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|a| format!("{a:?} is not valid Unicode"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    match parse(&args)? {
        Command::Help => {
            let codes = models::codes();
            let lines: Vec<_> = codes.chunks(10).map(|c| c.join(" ")).collect();
            // A reader that stops early, as `head` does, is not an error.
            let _ = io::stdout()
                .write_all(format!("{HELP}\nLanguages:\n  {}\n", lines.join("\n  ")).as_bytes());
            Ok(())
        }
        Command::Version => {
            let _ = io::stdout()
                .write_all(concat!("tinyasr-mic ", env!("CARGO_PKG_VERSION"), "\n").as_bytes());
            Ok(())
        }
        Command::Devices => {
            quiet_stderr()?;
            let mut names = String::new();
            for (name, default) in microphone::list()? {
                names += &name;
                names += if default { " (default)\n" } else { "\n" };
            }
            let _ = io::stdout().write_all(names.as_bytes());
            Ok(())
        }
        Command::Setup(langs) => {
            let files = models::for_setup(&langs)?;
            let dir = models::dir()?;
            for file in files {
                if file.path(&dir).is_file() {
                    eprintln!("{} is already installed", file.name);
                    continue;
                }
                eprint!("downloading {}", file.name);
                let live = io::stderr().is_terminal();
                let result = models::download(file, &dir, |percent| {
                    if live {
                        eprint!("\rdownloading {} {percent:>3}%", file.name);
                        let _ = io::stderr().flush();
                    }
                });
                eprintln!();
                result?;
            }
            Ok(())
        }
        Command::Dictation {
            device,
            max_seconds,
            langs,
        } => dictation::run(device.as_deref(), max_seconds, &langs),
    }
}

/// The real stderr, once `quiet_stderr` has taken its place.
#[cfg(unix)]
static STDERR: OnceLock<File> = OnceLock::new();

/// The audio libraries write to file descriptor 2: from here on only `complain` reaches the caller.
#[cfg(unix)]
fn quiet_stderr() -> Result<(), String> {
    use std::os::fd::AsFd;
    let quiet = || -> io::Result<()> {
        let real = io::stderr().as_fd().try_clone_to_owned()?;
        let null = File::options().write(true).open("/dev/null")?;
        let _ = STDERR.set(real.into());
        Ok(rustix::stdio::dup2_stderr(null)?)
    };
    quiet().map_err(|e| format!("cannot silence the audio libraries: {e}"))
}

#[cfg(not(unix))]
fn quiet_stderr() -> Result<(), String> {
    Ok(())
}

fn complain(message: &str) {
    let line = format!("{message}\n");
    #[cfg(unix)]
    if let Some(mut stderr) = STDERR.get() {
        let _ = stderr.write_all(line.as_bytes());
        return;
    }
    let _ = io::stderr().write_all(line.as_bytes());
}

fn main() -> ExitCode {
    // Also ends the dictation if it is a thread of the microphone that fails.
    std::panic::set_hook(Box::new(|info| {
        let info = info.to_string().replace('\n', " ");
        complain(&format!("a bug in tinyasr-mic, please report it: {info}"));
        std::process::exit(1);
    }));
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            complain(&e);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Command, String> {
        super::parse(&line.split(' ').map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn commands() {
        assert_eq!(parse("--help"), Ok(Command::Help));
        assert_eq!(parse("--version"), Ok(Command::Version));
        assert_eq!(parse("devices"), Ok(Command::Devices));
        assert_eq!(
            parse("setup en it"),
            Ok(Command::Setup(vec!["en".into(), "it".into()]))
        );
        assert_eq!(
            super::parse(&[]),
            Ok(Command::Dictation {
                device: None,
                max_seconds: 600,
                langs: vec![]
            })
        );
        assert_eq!(
            parse("en --device USB --max-seconds 5 it"),
            Ok(Command::Dictation {
                device: Some("USB".into()),
                max_seconds: 5,
                langs: vec!["en".into(), "it".into()]
            })
        );
    }

    #[test]
    fn argument_errors() {
        for line in [
            "--wrong",
            "-x",
            "setup",
            "setup en --wrong",
            "setup en --device USB",
            "devices en",
            "devices --max-seconds 5",
            "--device",
            "--device --max-seconds 5",
            "--max-seconds",
            "--max-seconds 0",
            "--max-seconds -1",
            "--max-seconds 1.5",
            "--max-seconds en",
        ] {
            let error = parse(line).expect_err(line);
            assert!(!error.contains('\n'), "{error}");
        }
    }
}
