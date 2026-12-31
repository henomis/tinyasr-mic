use std::path::Path;

use tinyasr::{SAMPLE_RATE, lid};

/// The speech that is enough to choose, in samples.
const ENOUGH: usize = 5 * SAMPLE_RATE as usize;

/// How many times as likely as English another language must be to be chosen.
const SURE: f32 = 2.0;

pub struct Detector {
    model: lid::Model,
    /// How much audio to have before the next look for speech.
    next: usize,
}

impl Detector {
    pub fn load(model: &Path, vad: &Path, threads: usize) -> Result<Self, String> {
        let read = |file| std::fs::read(file).map_err(|e| e.to_string());
        let mut model = lid::Model::from_bytes(&read(model)?)?;
        model.set_vad(&read(vad)?)?;
        model.set_threads(threads);
        Ok(Self {
            model,
            next: ENOUGH,
        })
    }

    /// Whether `audio`, all there is so far, has enough speech to choose.
    pub fn enough(&mut self, audio: &[f32]) -> bool {
        if audio.len() < self.next {
            return false;
        }
        // Each look starts from the beginning: a wait that grows keeps a long silence cheap.
        self.next = audio.len() + audio.len() / 8;
        self.model.speech(audio).is_some_and(|s| s.len() >= ENOUGH)
    }

    /// The index of the candidate language that is spoken.
    pub fn choose(&self, audio: &[f32], candidates: &[&str]) -> usize {
        let speech = self.model.speech(audio).unwrap_or_default();
        if speech.is_empty() {
            return choose(candidates, &[]);
        }
        let all = self.model.predict_parallel(&speech, lid::Mode::Fast);
        let among = self.model.restrict(&all, candidates);
        choose(candidates, &self.model.top(&among, among.len()))
    }
}

/// `heard` has the detector's languages with their probabilities, or nothing if there was no speech.
fn choose(candidates: &[&str], heard: &[(&str, f32)]) -> usize {
    // The detector knows most languages by their plain code only: variants are equally likely.
    let likely = |i: usize| {
        let code = candidates[i];
        let plain = code.split(['-', '_']).next().unwrap_or(code);
        let same = heard.iter().filter(|(l, _)| *l == code || *l == plain);
        same.map(|(_, p)| *p).fold(0.0, f32::max)
    };
    let mut best = 0;
    for i in 1..candidates.len() {
        // Of equally likely ones, the first.
        if likely(i) > likely(best) {
            best = i;
        }
    }
    match candidates.iter().position(|c| *c == "en") {
        Some(en) if heard.is_empty() || likely(best) < SURE * likely(en) => en,
        _ => best,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_a_candidate() {
        let choose = |candidates: &[&'static str], heard: &[(&str, f32)]| {
            candidates[choose(candidates, heard)]
        };
        // `other` does not count.
        let short = [("other", 0.68), ("it", 0.29), ("en", 0.03)];
        assert_eq!(choose(&["en", "it"], &short), "it");
        let unsure = [("it", 0.39), ("en", 0.2), ("fr", 0.1)];
        assert_eq!(choose(&["it", "en"], &unsure), "en");
        assert_eq!(choose(&["fr", "it"], &unsure), "it");
        assert_eq!(choose(&["it", "en"], &[("it", 0.4), ("en", 0.2)]), "it");
        assert_eq!(choose(&["it", "en"], &[]), "en");
        assert_eq!(choose(&["it", "fr"], &[]), "it");
    }

    #[test]
    fn chooses_among_variants() {
        let heard = [
            ("zh", 0.4),
            ("ku-Sorani", 0.3),
            ("sr", 0.2),
            ("ku-Kurmanji", 0.1),
            ("en", 0.0),
        ];
        for (candidates, right) in [
            (&["en", "zh-Hant", "zh-Hans"][..], 1),
            (&["en", "zh-Hans", "zh-Hant"], 1),
            (&["en", "ku-Kurmanji", "ku-Sorani"], 2),
            (&["en", "sr_latn"], 1),
        ] {
            assert_eq!(choose(candidates, &heard), right, "{candidates:?}");
        }
    }
}
