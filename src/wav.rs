//! A sound file for tests and for `just-speak --transcribe`: plain 16-bit WAV.

use std::path::Path;

pub fn read(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let data = std::fs::read(path).map_err(|why| why.to_string())?;
    parse(&data).ok_or_else(|| "Not a 16-bit WAV file.".into())
}

fn parse(data: &[u8]) -> Option<(Vec<f32>, u32)> {
    let two = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
    let four = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if data.get(..4)? != b"RIFF" || data.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut form) = (12, None);
    loop {
        let size = four(at + 4)? as usize;
        let inside = at + 8;
        match data.get(at..at + 4)? {
            b"fmt " => {
                if two(inside + 14)? != 16 {
                    return None;
                }
                form = Some((usize::from(two(inside + 2)?).max(1), four(inside + 4)?));
            }
            b"data" => {
                let (channels, rate) = form?;
                let sound = &data[inside..data.len().min(inside.checked_add(size)?)];
                let sound = sound
                    .chunks_exact(2 * channels)
                    .map(|one| f32::from(i16::from_le_bytes([one[0], one[1]])) / 32768.0)
                    .collect();
                return Some((sound, rate));
            }
            _ => {}
        }
        at = inside.checked_add(size + size % 2)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_files_are_refused() {
        assert!(parse(b"").is_none());
        assert!(parse(b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff").is_none());
        assert!(parse(b"RIFF\0\0\0\0WAVEfmt \x02\0\0\0\x01\0").is_none());
    }
}
