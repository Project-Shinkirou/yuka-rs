// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, runtime::MovieRequest};
use shinki_emu_sdk::video::{
    AudioOutputFormat, DecodeCompletion, DecodedMediaPacket as Packet, MpegProgramStreamDecoder,
    PcmQueue, VideoLimits,
};
use std::{
    collections::VecDeque,
    path::{Component, Path, PathBuf},
};

pub(super) struct Movie {
    pub id: u64,
    start: u64,
    decoder: Decoder,
    started: bool,
    queue: PcmQueue,
    frames: VecDeque<Packet>,
    eof: bool,
    end: u64,
    volume: f32,
}

fn source(root: &Path, resource: &str) -> Result<PathBuf> {
    let root = root.canonicalize()?;
    let mut path = root.clone();
    for part in Path::new(resource).components() {
        let Component::Normal(name) = part else {
            return Err("invalid movie path".into());
        };
        let mut exact = path.join(name);
        if !exact.try_exists()? {
            exact = std::fs::read_dir(&path)?
                .filter_map(|item| item.ok())
                .find(|item| item.file_name().eq_ignore_ascii_case(name))
                .ok_or("missing movie")?
                .path();
        }
        path = exact.canonicalize()?;
        if !path.starts_with(&root) {
            return Err("movie outside game root".into());
        }
    }
    if !path.is_file() {
        return Err("missing movie file".into());
    }
    Ok(path)
}

enum Decoder {
    #[cfg(target_os = "emscripten")]
    Browser(shinki_emu_sdk::video::BrowserMovieDecoder, Option<PathBuf>),
    Mpeg(Box<MpegProgramStreamDecoder>),
    #[cfg(windows)]
    Platform(shinki_emu_sdk::video::VideoDecoderWorker, bool),
}
impl Decoder {
    fn open(root: &Path, resource: &str) -> Result<Self> {
        let limits = VideoLimits {
            max_video_frame_bytes: 16 * 1024 * 1024,
            ..Default::default()
        };
        let audio = AudioOutputFormat {
            sample_rate: 48000,
            channels: 2,
        };
        #[cfg(any(windows, target_os = "emscripten"))]
        {
            // AndroidMovieHost.localMovie preference for optional user-supplied replacements.
            let path = Path::new(resource);
            let base = path
                .file_stem()
                .and_then(|n| n.to_str())
                .ok_or("invalid movie name")?;
            for candidate in [
                format!("movies/{base}.mp4"),
                path.with_extension("mp4").to_string_lossy().into_owned(),
            ] {
                #[cfg(target_os = "emscripten")]
                if let Ok(index) = std::fs::read_to_string(root.join(".mp4-paths")) {
                    let mut matches = index.lines().filter(|p| p.eq_ignore_ascii_case(&candidate));
                    if let Some(name) = matches.next()
                        && matches.next().is_none()
                        && let Ok(reader) =
                            shinki_emu_sdk::video::BrowserMovieDecoder::open(name, limits, 1)
                    {
                        return Ok(Self::Browser(reader, source(root, resource).ok()));
                    }
                }
                #[cfg(windows)]
                if let Ok(path) = source(root, &candidate) {
                    if path.metadata()?.len() > limits.max_encoded_bytes as u64 {
                        return Err("movie exceeds CoreKit limit".into());
                    }
                    let bytes = std::fs::read(path)?;
                    let worker = shinki_emu_sdk::video::VideoDecoderWorker::open_preferred_bytes(
                        &bytes,
                        None,
                        limits,
                        Some(audio),
                    )?;
                    return Ok(Self::Platform(worker, true));
                }
            }
        }
        Self::mpeg(&source(root, resource)?, limits, audio)
    }
    fn mpeg(path: &Path, limits: VideoLimits, audio: AudioOutputFormat) -> Result<Self> {
        let mut reader = MpegProgramStreamDecoder::open(path, limits, audio)?;
        if !matches!(reader.poll()?, Some(DecodeCompletion::Opened(_))) {
            return Err("movie did not open".into());
        }
        Ok(Self::Mpeg(Box::new(reader)))
    }
    fn batch(&mut self) -> Result<Option<DecodeCompletion>> {
        match self {
            #[cfg(target_os = "emscripten")]
            Self::Browser(reader, fallback) => {
                let mut ready = Vec::new();
                let mut drained = false;
                for _ in 0..4 {
                    match reader.poll() {
                        Ok(Some(DecodeCompletion::Packets { packets, eof })) => {
                            if !packets.is_empty() {
                                *fallback = None;
                            }
                            ready.extend(packets);
                            if eof {
                                drained = true;
                                break;
                            }
                        }
                        Ok(_) => break,
                        Err(e) => {
                            let Some(path) = fallback.take() else {
                                return Err(e.into());
                            };
                            *self = Self::mpeg(
                                &path,
                                VideoLimits {
                                    max_video_frame_bytes: 16 * 1024 * 1024,
                                    ..Default::default()
                                },
                                AudioOutputFormat {
                                    sample_rate: 48000,
                                    channels: 2,
                                },
                            )?;
                            return Ok(None);
                        }
                    }
                }
                Ok(
                    (drained || !ready.is_empty()).then_some(DecodeCompletion::Packets {
                        packets: ready,
                        eof: drained,
                    }),
                )
            }
            Self::Mpeg(reader) => {
                reader.request_next(8, 16 * 1024 * 1024)?;
                Ok(reader.poll()?)
            }
            #[cfg(windows)]
            Self::Platform(worker, pending) => {
                if !*pending {
                    worker.request_next(8, 16 * 1024 * 1024)?;
                    *pending = true;
                }
                match worker.poll()? {
                    None => Ok(None),
                    Some(DecodeCompletion::Opened(_)) => {
                        *pending = false;
                        Ok(None)
                    }
                    Some(value) => {
                        *pending = false;
                        Ok(Some(value))
                    }
                }
            }
        }
    }
}
impl Movie {
    pub fn open(root: &Path, request: &MovieRequest, start: u64) -> Result<Self> {
        let decoder = Decoder::open(root, &request.resource)?;
        Ok(Self {
            id: request.id,
            start,
            decoder,
            started: false,
            queue: PcmQueue::new(48000, 2, 1, 0, 96000, 128)?,
            frames: VecDeque::new(),
            eof: false,
            end: 0,
            volume: request.volume,
        })
    }
    pub fn step(
        &mut self,
        played: u64,
        accepted: u64,
        pcm: &mut [f32],
        frame: &mut Option<Vec<u8>>,
    ) -> Result<bool> {
        if !self.eof
            && self.frames.len() < 4
            && self.queue.can_buffer(12000, 8)
            && let Some(DecodeCompletion::Packets { packets, eof }) = self.decoder.batch()?
        {
            if !self.started {
                self.start = accepted;
                self.started = true;
            }
            self.eof = eof;
            for next in packets {
                match next {
                    Packet::Audio { packet, samples } => {
                        self.end = self
                            .end
                            .max(packet.pts_us.saturating_add(packet.duration_us));
                        self.queue.push(packet, samples)?;
                    }
                    Packet::Video { ref packet, .. } => {
                        self.end = self
                            .end
                            .max(packet.pts_us.saturating_add(packet.duration_us));
                        self.frames.push_back(next);
                    }
                }
            }
        }
        if !self.started {
            return Ok(false);
        }
        let now = played.saturating_sub(self.start).saturating_mul(1000000) / 48000;
        self.queue.mix_into(pcm)?;
        for sample in pcm {
            *sample *= self.volume;
        }
        let mut due = None;
        while matches!(self.frames.front(),Some(Packet::Video{packet,..}) if packet.pts_us<=now) {
            due = self.frames.pop_front();
        }
        if let Some(Packet::Video { packet, bgra8 }) = due {
            let w = packet.width as usize;
            let h = packet.height as usize;
            let bytes: &[u8] = bgra8.as_ref();
            if w == 0
                || h == 0
                || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(bytes.len())
            {
                return Err("bad movie raster".into());
            }
            let mut pixels = vec![0; 800 * 600 * 4];
            for p in pixels.chunks_exact_mut(4) {
                p[3] = 255;
            }
            let scale = (800.0 / w as f64).min(600.0 / h as f64);
            let width = ((w as f64 * scale).round() as usize).clamp(1, 800);
            let height = ((h as f64 * scale).round() as usize).clamp(1, 600);
            for y in 0..height {
                for x in 0..width {
                    let from = 4 * ((y * h / height) * w + x * w / width);
                    let to = 4 * ((y + (600 - height) / 2) * 800 + x + (800 - width) / 2);
                    pixels[to..to + 3].copy_from_slice(&[
                        bytes[from + 2],
                        bytes[from + 1],
                        bytes[from],
                    ]);
                }
            }
            *frame = Some(pixels);
        }
        Ok(self.eof && self.frames.is_empty() && self.queue.is_empty() && now >= self.end)
    }
}
#[cfg(test)]
mod movie_contract {
    use super::*;
    #[test]
    fn movie_paths_stay_inside_game_mount() {
        let dir = std::env::current_dir().unwrap();
        assert!(source(&dir, "../Cargo.toml").is_err());
        assert!(source(&dir, "/Cargo.toml").is_err());
        assert_eq!(
            source(&dir, "CARGO.TOML").unwrap(),
            dir.join("Cargo.toml").canonicalize().unwrap()
        );
    }
}
