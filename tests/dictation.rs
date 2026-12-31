//! Runs the real command, with a clip in place of the microphone.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tinyasr-mic"));
    command
        .args(args)
        .env_remove("TINYASR_MIC_CLIP")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn clip(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/clips")
        .join(name)
}

/// An empty directory of its own for each test.
fn empty_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tinyasr-mic-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The error of a command that must fail and print no text.
fn error(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!(error.lines().count(), 1, "{error}");
    error
}

#[test]
fn errors() {
    let dir = empty_dir("errors");
    let run = |args: &[&str], clip: Option<&Path>| {
        let mut command = command(args);
        command.env("TINYASR_MIC_HOME", &dir);
        if let Some(clip) = clip {
            command.env("TINYASR_MIC_CLIP", clip);
        }
        error(&mut command)
    };
    assert_eq!(
        run(&["--max-seconds", "0"], None),
        "--max-seconds needs a positive whole number, not \"0\"\n"
    );
    assert_eq!(
        run(&["xx"], None),
        "unknown language \"xx\": see tinyasr-mic --help\n"
    );
    assert_eq!(
        run(&["it"], None),
        "no model for it: run tinyasr-mic setup it\n"
    );

    for name in ["silero_vad.onnx", "tinylid.bin", "en-es-it-pt.tzf"] {
        fs::write(dir.join(name), "damaged").unwrap();
    }
    assert!(
        run(&["it"], Some(&dir.join("missing"))).starts_with("cannot read "),
        "missing clip"
    );
    let damaged = run(&["it"], Some(&clip("it.pcm")));
    assert!(damaged.starts_with("cannot load the model"), "{damaged}");
    assert!(
        damaged.ends_with("then run tinyasr-mic setup it\n"),
        "{damaged}"
    );
    fs::remove_dir_all(dir).unwrap();
}

/// Runs a dictation of a clip that the time limit ends.
fn dictate(clip: &Path, lang: &str) -> Output {
    command(&["--max-seconds", "1", lang])
        .env("TINYASR_MIC_CLIP", clip)
        .output()
        .unwrap()
}

fn assert_heard(output: &Output, words: &[&str]) {
    let text = str::from_utf8(&output.stdout).unwrap();
    let error = str::from_utf8(&output.stderr).unwrap();
    assert_eq!((output.status.code(), error), (Some(0), ""), "{text}");
    assert!(
        text.ends_with('\n') && text.lines().count() == 1,
        "{text:?}"
    );
    let text = text.to_lowercase();
    for word in words {
        assert!(text.contains(word), "no {word:?} in {text:?}");
    }
}

const ENGLISH: &[&str] = &["fellow americans", "ask not", "do for you", "your country"];

#[test]
#[ignore = "needs models"]
fn english_until_the_time_limit() {
    assert_heard(&dictate(&clip("en.pcm"), "en"), ENGLISH);
}

#[test]
#[ignore = "needs models"]
fn italian_until_the_time_limit() {
    let words = ["non appena", "corrente", "nuoto", "difficile del normale"];
    assert_heard(&dictate(&clip("it.pcm"), "it"), &words);
}

#[test]
#[ignore = "needs models"]
fn silence_gives_nothing() {
    let dir = empty_dir("silence");
    let silence = dir.join("silence.pcm");
    fs::write(&silence, vec![0; 5 * 32_000]).unwrap();
    let output = dictate(&silence, "en");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!((output.stdout, output.stderr), (vec![], vec![]));
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
#[ignore = "needs models"]
fn interrupt_to_the_group_right_after_the_start() {
    use rustix::process::{Pid, Signal, kill_process_group};
    use std::os::unix::process::CommandExt;
    use std::time::Duration;

    for signals in [
        &[Signal::INT][..],
        &[Signal::INT, Signal::INT],
        &[Signal::TERM],
        &[Signal::HUP],
    ] {
        let child = command(&["en"])
            .env("TINYASR_MIC_CLIP", clip("en.pcm"))
            .process_group(0)
            .spawn()
            .unwrap();
        // Until the process has started, nothing can catch a signal.
        std::thread::sleep(Duration::from_millis(100));
        for signal in signals {
            kill_process_group(Pid::from_child(&child), *signal).unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_heard(&child.wait_with_output().unwrap(), ENGLISH);
    }
}
