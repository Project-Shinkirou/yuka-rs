use crate::{Result, adapter::Player};
use lewton::inside_ogg::OggStreamReader;
use shinki_emu_sdk::{host_audio::HostAudioSink, runtime::AudioSink};
use std::{collections::BTreeMap, fs::File, sync::Arc, time::Instant};

struct Channel {
    file: String,
    generation: u64,
    volume: f32,
    looping: bool,
    reader: Option<OggStreamReader<File>>,
    packet: Vec<i16>,
    index: usize,
    phase: u64,
}
impl Channel {
    fn play(&mut self) -> Result<()> {
        let reader = OggStreamReader::new(File::open(&self.file)?)?;
        if !(1..=2).contains(&reader.ident_hdr.audio_channels)
            || !(8000..=192000).contains(&reader.ident_hdr.audio_sample_rate)
        {
            return Err("unsupported Vorbis format".into());
        }
        self.reader = Some(reader);
        self.packet.clear();
        self.index = 0;
        self.phase = 0;
        Ok(())
    }
    fn mix(&mut self, output: &mut [f32]) -> Result<bool> {
        for frame in output.chunks_exact_mut(2) {
            let mut restarted = false;
            loop {
                let Some(reader) = self.reader.as_mut() else {
                    return Ok(false);
                };
                let n = reader.ident_hdr.audio_channels as usize;
                if self.index < self.packet.len() {
                    for c in 0..2 {
                        frame[c] += self.packet[self.index + c % n] as f32 * self.volume / 32768.0;
                    }
                    self.phase += reader.ident_hdr.audio_sample_rate as u64;
                    self.index += (self.phase / 48000) as usize * n;
                    self.phase %= 48000;
                    break;
                }
                self.index -= self.packet.len();
                match reader.read_dec_packet_itl()? {
                    Some(p) => self.packet = p,
                    None if self.looping && !restarted => {
                        self.play()?;
                        restarted = true;
                    }
                    None => {
                        self.reader = None;
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    }
}
pub(super) struct Mixer {
    movie: Option<super::movie::Movie>,
    pub frame: Option<Vec<u8>>,
    pub resumed: bool,
    sink: Arc<HostAudioSink>,
    channels: BTreeMap<i32, Channel>,
    paused: bool,
    last: Instant,
    pending: Vec<(i32, u64, u64)>,
}
impl Mixer {
    pub fn new(sink: Arc<HostAudioSink>) -> Self {
        Self {
            sink,
            movie: None,
            frame: None,
            resumed: false,
            channels: BTreeMap::new(),
            paused: false,
            last: Instant::now(),
            pending: Vec::new(),
        }
    }
    pub fn skip(&mut self, player: &mut Player) -> Result<()> {
        if let Some(request) = player.runtime.movie_request() {
            let id = request.id;
            self.movie = None;
            self.frame = None;
            self.sink.flush()?;
            player.runtime.complete_movie(id, None)?;
        }
        Ok(())
    }
    pub fn pump(&mut self, player: &mut Player) -> Result<()> {
        // A new upstream Runtime owns a fresh Sound table. Discard old generations
        // before processing its initial events, even when the previous menu was paused.
        if std::mem::take(&mut player.menu.replaced) {
            self.sink.flush()?;
            self.channels.clear();
            self.pending.clear();
            self.movie = None;
            self.frame = None;
            self.paused = false;
            self.last = Instant::now();
        }
        for e in player.audio() {
            match e.op {
                "load" => {
                    self.channels.insert(
                        e.slot,
                        Channel {
                            file: e.path.ok_or("missing audio path")?,
                            generation: e.generation,
                            volume: e.volume,
                            looping: false,
                            reader: None,
                            packet: vec![],
                            index: 0,
                            phase: 0,
                        },
                    );
                }
                "delete" => {
                    self.channels.remove(&e.slot);
                }
                "pause_all" => {
                    self.paused = true;
                    self.sink.flush()?;
                }
                "resume_all" => self.paused = false,
                _ => {
                    if let Some(ch) = self.channels.get_mut(&e.slot) {
                        ch.volume = e.volume;
                        ch.looping = e.looping;
                        match e.op {
                            "play" => {
                                self.pending.retain(|p| p.0 != e.slot);
                                ch.generation = e.generation;
                                ch.play()?;
                            }
                            "stop" => {
                                self.pending.retain(|p| p.0 != e.slot);
                                ch.reader = None;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let now = Instant::now();
        let frames = ((now - self.last).as_nanos() * 48000 / 1_000_000_000).min(4800) as usize;
        if frames == 0 {
            return Ok(());
        }
        self.last = now;
        if self.paused {
            return Ok(());
        }
        let mut pcm = vec![0.0; frames * 2];
        self.resumed = false;
        if let Some(request) = player.runtime.movie_request() {
            let id = request.id;
            let progress = self.sink.progress()?;
            let result = (|| -> Result<bool> {
                if self.movie.as_ref().is_none_or(|m| m.id != id) {
                    self.movie = Some(super::movie::Movie::open(
                        &player.root,
                        request,
                        progress.accepted_frames,
                    )?);
                }
                self.movie.as_mut().unwrap().step(
                    progress.played_frames,
                    progress.accepted_frames,
                    &mut pcm,
                    &mut self.frame,
                )
            })();
            if !matches!(result, Ok(false)) {
                self.movie = None;
                let reason = result.err().map(|err| err.to_string());
                player.runtime.complete_movie(id, reason.as_deref())?;
                self.resumed = true;
            }
        } else {
            self.movie = None;
        }
        let mut finished = vec![];
        for (&slot, ch) in &mut self.channels {
            if ch.mix(&mut pcm)? {
                finished.push((slot, ch.generation));
            }
        }
        for s in &mut pcm {
            *s = s.clamp(-1., 1.);
        }
        if self.sink.write(pcm)?.is_none() {
            return Ok(());
        }
        let progress = self.sink.progress()?;
        self.pending.extend(
            finished
                .into_iter()
                .map(|(s, g)| (s, g, progress.accepted_frames)),
        );
        self.pending.retain(|&(slot, generation, end)| {
            if progress.played_frames >= end {
                player.completed(slot, generation, None);
                false
            } else {
                true
            }
        });
        Ok(())
    }
}
