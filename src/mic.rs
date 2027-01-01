//! The microphone. Open only while the user holds the key.

use std::sync::mpsc::{Receiver, channel};

use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

const NONE: &str = "I found no microphone.";
const BUSY: &str = "I cannot open the microphone.";

pub struct Open {
    /// Closes the microphone when it goes.
    _stream: Option<Stream>,
    pub sound: Receiver<Vec<f32>>,
    pub rate: u32,
}

/// Name for the user, and the lasting name for the settings.
pub fn all() -> Vec<(String, String)> {
    let Ok(devices) = cpal::default_host().input_devices() else {
        return Vec::new();
    };
    devices
        .filter_map(|device| {
            let name = device.description().ok()?.name().to_owned();
            Some((name, device.id().ok()?.to_string()))
        })
        .collect()
}

/// The chosen one, or the computer's own choice when it is not there.
pub fn open(chosen: &str) -> Result<Open, String> {
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("JUST_SPEAK_SOUND") {
        return from_file(file.as_ref());
    }
    let host = cpal::default_host();
    let wanted = chosen.parse().ok().and_then(|id| host.device_by_id(&id));
    let device = wanted.or_else(|| host.default_input_device()).ok_or(NONE)?;
    let config = device.default_input_config().map_err(|_| NONE)?;
    let kind = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let (stream, sound) = match kind {
        SampleFormat::F32 => start::<f32>(&device, config),
        SampleFormat::I16 => start::<i16>(&device, config),
        SampleFormat::U16 => start::<u16>(&device, config),
        SampleFormat::I32 => start::<i32>(&device, config),
        _ => Err(BUSY.into()),
    }?;
    stream.play().map_err(|_| BUSY)?;
    Ok(Open {
        _stream: Some(stream),
        sound,
        rate: config.sample_rate,
    })
}

/// To try things without speaking: a sound file, as fast as one speaks, and
/// then quiet.
#[cfg(debug_assertions)]
fn from_file(file: &std::path::Path) -> Result<Open, String> {
    let (words, rate) = crate::wav::read(file)?;
    let (out, sound) = channel();
    std::thread::spawn(move || {
        let piece = rate as usize / 50;
        let quiet = std::iter::repeat_n(0.0001, rate as usize * 60);
        let all: Vec<f32> = words.into_iter().chain(quiet).collect();
        for piece in all.chunks(piece) {
            if out.send(piece.to_vec()).is_err() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
    Ok(Open {
        _stream: None,
        sound,
        rate,
    })
}

fn start<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
) -> Result<(Stream, Receiver<Vec<f32>>), String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let (out, sound) = channel();
    let channels = usize::from(config.channels).max(1);
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _: &_| {
                let _ = out.send(one_channel(data, channels));
            },
            |_| {},
            None,
        )
        .map_err(|_| BUSY)?;
    Ok((stream, sound))
}

fn one_channel<T: Sample>(data: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    data.chunks_exact(channels)
        .map(|all| all.iter().map(|one| f32::from_sample(*one)).sum::<f32>() / channels as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_channels_become_one() {
        assert_eq!(one_channel(&[1.0_f32, 0.0, 0.5, 0.5], 2), [0.5, 0.5]);
        assert_eq!(one_channel(&[i16::MIN, 0], 1), [-1.0, 0.0]);
    }
}
