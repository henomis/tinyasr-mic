use std::cell::OnceCell;
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use tinyasr::{DEFAULT_BEAM, Models, Transcription};

use crate::detector::Detector;
use crate::microphone::{self, Event, Message, Resampler};
use crate::models;

/// How long the microphone may still hold audio from before the end.
const HELD: Duration = Duration::from_millis(200);

/// How long to wait for the block being filled at the end: some microphones send large ones.
const LAST_BLOCK: Duration = Duration::from_secs(1);

/// A microphone that sends nothing for this long, not even silence, has failed. After an error this
/// ends the dictation; without one it may still come back, and is only told at the end.
const GRACE: Duration = Duration::from_secs(2);

pub fn run(device: Option<&str>, max_seconds: u32, langs: &[String]) -> Result<(), String> {
    let (sender, messages) = channel();
    let stop = sender.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send((Instant::now(), Event::Stop));
    })
    .map_err(|e| format!("cannot listen for ctrl+c: {e}"))?;
    crate::quiet_stderr()?;

    let dir = models::dir()?;
    let candidates = models::for_dictation(langs, &dir)?;

    let (rate, stream) = microphone::open(device, sender)?;
    let opened = Instant::now();
    let end = opened + Duration::from_secs(max_seconds.into());

    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let vad = models::VOICE_DETECTION.path(&dir);
    let damaged = |what, file: &Path, lang, e| {
        format!(
            "cannot load the {what} ({e}): delete {} and {}, then run tinyasr-mic setup {lang}",
            file.display(),
            vad.display()
        )
    };
    let models = OnceCell::new();
    let start = |choice: usize| {
        let (lang, model) = candidates[choice];
        let file = model.file.path(&dir);
        let mut loaded = Models::load_file(&file, &vad)
            .map_err(|e| damaged("model", &file, lang, e.to_string()))?;
        loaded.set_threads(threads);
        Transcription::new(models.get_or_init(|| loaded), lang, DEFAULT_BEAM)
    };

    let codes: Vec<_> = candidates.iter().map(|(lang, _)| *lang).collect();
    let mut detector = None;
    let mut transcription = None;
    if codes.len() > 1 {
        let file = models::DETECTOR.path(&dir);
        detector = Some(
            Detector::load(&file, &vad, threads)
                .map_err(|e| damaged("detector", &file, codes[0], e))?,
        );
    } else {
        transcription = Some(start(0)?);
    }
    let mut resampler = Resampler::new(rate);
    let mut text = String::new();
    // What no transcription has yet.
    let mut audio = Vec::new();
    let mut hear = |samples: &[f32], last: bool| -> Result<(), String> {
        audio.extend_from_slice(samples);
        if let Some(d) = &mut detector
            && (last || d.enough(&audio))
        {
            transcription = Some(start(d.choose(&audio, &codes))?);
            detector = None;
        }
        if let Some(transcription) = &mut transcription {
            transcription.push(&audio);
            audio.clear();
            if last {
                transcription.finish();
            }
            add_words(&mut text, transcription);
        }
        Ok(())
    };

    let failure = listen(&messages, opened, end, |block| {
        hear(&resampler.push(block), false)
    })?;
    drop(stream);
    hear(&resampler.finish(), true)?;

    if !text.is_empty() {
        text.push('\n');
        io::stdout()
            .write_all(text.as_bytes())
            .map_err(|e| format!("cannot write the text: {e}"))?;
    }
    failure.map_or(Ok(()), |e| {
        Err(format!(
            "the microphone stopped working, check it and try again: {e}"
        ))
    })
}

/// Hands over the audio until a stop, `end` or a failure of the microphone, which is returned. An
/// error of `audio` ends it at once.
fn listen(
    messages: &Receiver<Message>,
    opened: Instant,
    mut end: Instant,
    mut audio: impl FnMut(&[f32]) -> Result<(), String>,
) -> Result<Option<String>, String> {
    let mut failure: Option<(Instant, String)> = None;
    let mut last_audio = opened;
    loop {
        // An error may have delayed the last block: only its absence makes a failure.
        let limit = match &failure {
            Some((since, _)) => (end + LAST_BLOCK).min(*since + GRACE),
            None if last_audio <= end => end + LAST_BLOCK,
            None => end + HELD,
        };
        let wait = limit.saturating_duration_since(Instant::now());
        // What came in time counts, even if the models were still loading then.
        match messages.recv_timeout(wait) {
            Ok((at, event)) if at <= limit => match event {
                Event::Audio(block) => {
                    failure = None;
                    last_audio = at;
                    audio(&block)?;
                }
                Event::Stop => end = end.min(at),
                Event::Failed(e) => {
                    failure.get_or_insert((at, e));
                }
            },
            _ => {
                let stalled = end.saturating_duration_since(last_audio) > GRACE;
                return Ok(failure
                    .map(|(_, e)| e)
                    .or(stalled.then(|| "no sound comes from it".into())));
            }
        }
    }
}

fn add_words(text: &mut String, transcription: &mut Transcription) {
    for word in transcription.flatten() {
        if !word.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Listens to messages that came at these milliseconds, with a limit of 10 seconds. Returns
    /// the audio heard and the failure.
    fn hear(events: Vec<(u64, Event)>) -> (Vec<f32>, Option<String>) {
        // Everything is in the past, as after a slow load of the models: nothing to wait for.
        let start = Instant::now() - Duration::from_secs(20);
        let (sender, messages) = channel();
        for (ms, event) in events {
            sender
                .send((start + Duration::from_millis(ms), event))
                .unwrap();
        }
        let mut heard = Vec::new();
        let failure = listen(&messages, start, start + Duration::from_secs(10), |block| {
            heard.extend_from_slice(block);
            Ok(())
        })
        .unwrap();
        (heard, failure)
    }

    fn audio(n: f32) -> Event {
        Event::Audio(vec![n])
    }

    fn failed(e: &str) -> Event {
        Event::Failed(e.into())
    }

    #[test]
    fn takes_what_the_microphone_holds_at_the_stop() {
        let events = vec![
            (0, audio(1.0)),
            (100, Event::Stop),
            (250, audio(2.0)),
            (290, Event::Stop),
            (350, audio(3.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
        // A stop before the microphone opens.
        assert_eq!(
            hear(vec![(0, Event::Stop), (50, audio(1.0))]),
            (vec![1.0], None)
        );
    }

    #[test]
    fn ends_at_the_limit() {
        let events = vec![
            (9_999, audio(1.0)),
            (10_199, audio(2.0)),
            (10_201, audio(3.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
        // Large blocks.
        let events = vec![
            (9_900, audio(1.0)),
            (10_400, audio(2.0)),
            (10_900, audio(3.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
    }

    #[test]
    fn waits_for_the_last_block() {
        let events = vec![
            (0, audio(1.0)),
            (100, Event::Stop),
            (612, audio(2.0)),
            (700, audio(3.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
        let events = vec![(0, audio(1.0)), (100, Event::Stop), (1_101, audio(2.0))];
        assert_eq!(hear(events), (vec![1.0], None));
        // An overrun just before the stop, or just after it.
        let events = vec![
            (0, audio(1.0)),
            (90, failed("overrun")),
            (100, Event::Stop),
            (612, audio(2.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
        let events = vec![
            (0, Event::Stop),
            (150, audio(1.0)),
            (190, failed("overrun")),
            (210, audio(2.0)),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
        let events = vec![
            (0, audio(1.0)),
            (90, failed("unplugged")),
            (100, Event::Stop),
        ];
        assert_eq!(hear(events), (vec![1.0], Some("unplugged".into())));
    }

    #[test]
    fn tells_a_failure_from_an_error() {
        let events = vec![
            (0, audio(1.0)),
            (10, failed("overrun")),
            (20, audio(2.0)),
            (30, failed("unplugged")),
            (40, failed("again")),
            (3_000, failed("again")),
        ];
        assert_eq!(hear(events), (vec![1.0, 2.0], Some("unplugged".into())));
        let events = vec![
            (0, failed("overrun")),
            (1_000, audio(1.0)),
            (2_000, Event::Stop),
        ];
        assert_eq!(hear(events), (vec![1.0], None));
    }

    #[test]
    fn tells_a_microphone_that_went_dead() {
        let dead = Some("no sound comes from it".to_string());
        assert_eq!(hear(vec![]), (vec![], dead.clone()));
        let events = vec![(0, audio(1.0)), (3_000, Event::Stop)];
        assert_eq!(hear(events), (vec![1.0], dead));
        // It may come back.
        let events = vec![(0, audio(1.0)), (5_000, audio(2.0)), (5_100, Event::Stop)];
        assert_eq!(hear(events), (vec![1.0, 2.0], None));
    }
}
