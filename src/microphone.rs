use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, FromSample, I24, Sample, U24};

/// What a dictation waits for, with the time it happened.
pub type Message = (Instant, Event);

pub enum Event {
    /// Mono, at the rate `open` returned.
    Audio(Vec<f32>),
    Stop,
    /// The microphone may go on after it.
    Failed(String),
}

fn host() -> Result<cpal::Host, String> {
    // `cpal::default_host` panics where the system has no audio.
    let id = cpal::available_hosts().into_iter().next();
    id.ok_or("this system has no audio".to_string())
        .and_then(|id| {
            cpal::host_from_id(id).map_err(|e| format!("cannot use the audio of this system: {e}"))
        })
}

/// What `devices` prints and `--device` takes.
/// shortcut: outside Linux, only the first of two microphones with the same name can be chosen,
/// until somebody has two
fn name(device: &cpal::Device) -> String {
    // ALSA gives the same description to many devices, only the id tells them apart.
    if cfg!(target_os = "linux")
        && let Ok(id) = device.id()
    {
        return id.id().to_string();
    }
    device.to_string()
}

fn devices(host: &cpal::Host) -> Result<impl Iterator<Item = cpal::Device>, String> {
    host.input_devices()
        .map_err(|e| format!("cannot list the microphones: {e}"))
}

/// The name of each microphone, and whether it is the default.
pub fn list() -> Result<Vec<(String, bool)>, String> {
    let host = host()?;
    let default = host.default_input_device();
    let list: Vec<_> = devices(&host)?
        .map(|d| (name(&d), Some(&d) == default.as_ref()))
        .collect();
    if list.is_empty() {
        return Err("no microphone found: connect one and try again".into());
    }
    Ok(list)
}

/// Starts to send what the microphone hears. Returns its sample rate, and the stream, which
/// listens until it is dropped.
pub fn open(
    device: Option<&str>,
    messages: Sender<Message>,
) -> Result<(u32, Option<cpal::Stream>), String> {
    if let Some(clip) = std::env::var_os("TINYASR_MIC_CLIP") {
        let clip = std::fs::read(&clip).map_err(|e| format!("cannot read {clip:?}: {e}"))?;
        play(&clip, messages);
        return Ok((tinyasr::SAMPLE_RATE, None));
    }
    let host = host()?;
    let device = match device {
        Some(wanted) => devices(&host)?.find(|d| name(d) == wanted).ok_or(format!(
            "no microphone {wanted:?}: run tinyasr-mic devices to see their names"
        ))?,
        None => host
            .default_input_device()
            .ok_or("no microphone found: connect one and try again")?,
    };
    let failed = |e| {
        format!("cannot open the microphone, run tinyasr-mic devices to choose another one: {e}")
    };
    let config = device.default_input_config().map_err(failed)?;
    if config.sample_format().is_dsd() {
        return Err(failed(cpal::ErrorKind::UnsupportedConfig.into()));
    }
    let channels = config.channels().into();
    let errors = messages.clone();
    let stream = device
        .build_input_stream_raw(
            config.config(),
            config.sample_format(),
            move |data, _| {
                let _ = messages.send((Instant::now(), Event::Audio(mono(data, channels))));
            },
            move |e| {
                let _ = errors.send((Instant::now(), Event::Failed(e.to_string())));
            },
            None,
        )
        .map_err(failed)?;
    stream.play().map_err(failed)?;
    Ok((config.sample_rate(), Some(stream)))
}

/// Sends a clip at once, then silence.
fn play(clip: &[u8], messages: Sender<Message>) {
    let mut block: Vec<f32> = clip
        .as_chunks()
        .0
        .iter()
        .map(|s| i16::from_le_bytes(*s).to_sample())
        .collect();
    std::thread::spawn(move || {
        while messages.send((Instant::now(), Event::Audio(block))).is_ok() {
            block = vec![0.0; 1600];
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

fn mono(data: &Data, channels: usize) -> Vec<f32> {
    // `as_slice` gives nothing for any format but the right one.
    None.or_else(|| data.as_slice().map(|d| mix::<f32>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<f64>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<i8>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<i16>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<I24>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<i32>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<i64>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<u8>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<u16>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<U24>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<u32>(d, channels)))
        .or_else(|| data.as_slice().map(|d| mix::<u64>(d, channels)))
        .expect("`open` refuses the other formats")
}

fn mix<T: Sample>(data: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    data.chunks_exact(channels)
        .map(|frame| frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32)
        .collect()
}

/// `tinyasr::lid::resample` to 16 kHz, block by block: the results joined are the same as those of
/// the whole audio at once.
pub struct Resampler {
    rate: u32,
    /// The fewest input samples that make a whole number of output samples. Input is only cut at a
    /// multiple of it.
    step: usize,
    /// The input that an output sample needs on each side: a multiple of `step`.
    context: usize,
    input: Vec<f32>,
    /// How much of `input` is only the context of what comes next.
    done: usize,
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        let (mut a, mut b) = (rate, tinyasr::SAMPLE_RATE);
        while b > 0 {
            (a, b) = (b, a % b);
        }
        let step = (rate / a) as usize;
        // The filter has 16 zero crossings on each side, at the lower of the two rates.
        let reach = 16 * rate.div_ceil(tinyasr::SAMPLE_RATE) as usize;
        Self {
            rate,
            step,
            context: (reach + 1).next_multiple_of(step),
            input: Vec::new(),
            done: 0,
        }
    }

    fn output(&self, input: usize) -> usize {
        (input as u64 * u64::from(tinyasr::SAMPLE_RATE) / u64::from(self.rate)) as usize
    }

    pub fn push(&mut self, block: &[f32]) -> Vec<f32> {
        self.input.extend_from_slice(block);
        let ready = self.input.len().saturating_sub(self.context) / self.step * self.step;
        // The filter is computed again at each call: not for less than 100 ms.
        if ready < self.done + self.rate as usize / 10 {
            return Vec::new();
        }
        let mut out = tinyasr::lid::resample(&self.input, self.rate, tinyasr::SAMPLE_RATE);
        out.truncate(self.output(ready));
        out.drain(..self.output(self.done));
        let old = ready.saturating_sub(self.context);
        self.input.drain(..old);
        self.done = ready - old;
        out
    }

    /// The rest, after the last block.
    pub fn finish(self) -> Vec<f32> {
        let mut out = tinyasr::lid::resample(&self.input, self.rate, tinyasr::SAMPLE_RATE);
        out.drain(..self.output(self.done));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_to_mono() {
        assert_eq!(mix(&[0.5f32, -0.5, 1.0, 0.0], 2), [0.0, 0.5]);
        assert_eq!(mix(&[i16::MIN, 0, 16384], 1), [-1.0, 0.0, 0.5]);
        assert_eq!(mix(&[0u8, 128, 128, 128], 4), [-0.25]);
    }

    #[test]
    fn resamples_by_blocks_as_at_once() {
        for rate in [48000, 44100, 16000, 8000, 96000, 22050] {
            // Noise: every sample counts.
            let mut seed = 1u32;
            let clip: Vec<f32> = (0..rate + 123)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    seed as f32 / u32::MAX as f32 - 0.5
                })
                .collect();
            let whole = tinyasr::lid::resample(&clip, rate, 16000);
            for size in [1, 7, 480, 1024, 5000, clip.len()] {
                // A table is computed at each block: tiny blocks only for a short clip.
                let clip = if size < 100 { &clip[..3000] } else { &clip[..] };
                let whole = if size < 100 {
                    &tinyasr::lid::resample(clip, rate, 16000)
                } else {
                    &whole
                };
                let mut resampler = Resampler::new(rate);
                let mut joined = Vec::new();
                for block in clip.chunks(size) {
                    joined.extend(resampler.push(block));
                }
                joined.extend(resampler.finish());
                assert_eq!(joined.len(), whole.len(), "{rate} {size}");
                assert!(joined == *whole, "{rate} {size}");
            }
        }
    }
}
