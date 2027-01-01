//! Music that repeats, in layers that are heard together. It is decoded while it plays: a whole
//! tune without compression takes 16 MB for each layer, and reading it at once stops a web game.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use kira::Frame;
use kira::info::Info;
use kira::sound::{Sound, SoundData};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoder;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;

use crate::PlatformError;

const MOST_LAYERS: usize = 8;

/// A tune in memory, as compressed as its files. Cloning it does not copy the audio.
#[derive(Clone)]
pub struct Music(Arc<Tune>);

struct Tune {
    layers: Vec<Arc<[u8]>>,
    /// The layers have the same rate and the same length, in samples.
    rate: u32,
    length: u64,
}

impl Music {
    /// From one to eight OGG Vorbis files that are heard together, as the instruments of a band.
    /// All of them need the same length and the same sample rate. At the end they begin again.
    pub fn from_ogg(layers: &[&[u8]]) -> Result<Self, PlatformError> {
        if layers.is_empty() || layers.len() > MOST_LAYERS {
            return Err(error(format!(
                "it has {} layers, and can have 1 to {MOST_LAYERS}",
                layers.len()
            )));
        }
        let layers: Vec<Arc<[u8]>> = layers.iter().map(|bytes| Arc::from(*bytes)).collect();
        let mut same = None;
        for (i, bytes) in layers.iter().enumerate() {
            let (_, rate, length) =
                open(bytes).map_err(|cause| error(format!("layer {i}: {cause}")))?;
            let (first_rate, first_length) = *same.get_or_insert((rate, length));
            if (rate, length) != (first_rate, first_length) {
                return Err(error(format!(
                    "layer {i} has {length} samples at {rate} Hz, and layer 0 has {first_length} at {first_rate} Hz"
                )));
            }
        }
        let (rate, length) = same.unwrap_or_default();
        Ok(Self(Arc::new(Tune { layers, rate, length })))
    }

    /// How long it takes to begin again.
    pub fn seconds(&self) -> f32 {
        (self.0.length as f64 / f64::from(self.0.rate)) as f32
    }

    /// The same for all its clones, and different for any other music.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// What the sound card plays, and how to change it meanwhile.
    pub(crate) fn start(&self, volumes: &[f32], seconds: f32) -> (Player, Control) {
        let control = Control(Arc::new(Wanted {
            volumes: self.0.layers.iter().map(|_| AtomicU32::default()).collect(),
            seconds: AtomicU32::default(),
            is_over: AtomicBool::new(false),
        }));
        control.set(volumes, seconds);
        let layers =
            self.0.layers.iter().map(|bytes| Layer::new(bytes.clone(), self.0.length)).collect();
        let gains = (0..self.0.layers.len()).map(|i| control.0.volume(i)).collect();
        let player = Player {
            layers,
            gains,
            rate: f64::from(self.0.rate),
            whole: 0.0,
            near: [Frame::ZERO; 4],
            between: 0.0,
            wanted: control.0.clone(),
        };
        (player, control)
    }
}

fn error(cause: String) -> PlatformError {
    PlatformError::Music(cause)
}

/// What the game asks for. The sound card reads it from another thread.
struct Wanted {
    /// Bits of an `f32`, from 0 to 1.
    volumes: Vec<AtomicU32>,
    /// How long a change from silence to the whole volume takes.
    seconds: AtomicU32,
    is_over: AtomicBool,
}

impl Wanted {
    fn volume(&self, layer: usize) -> f32 {
        f32::from_bits(self.volumes[layer].load(Relaxed))
    }
}

pub(crate) struct Control(Arc<Wanted>);

impl Control {
    /// The layers without a volume are silent.
    pub fn set(&self, volumes: &[f32], seconds: f32) {
        self.0.seconds.store(clean(seconds, f32::MAX).to_bits(), Relaxed);
        for (i, wanted) in self.0.volumes.iter().enumerate() {
            wanted.store(clean(volumes.get(i).copied().unwrap_or(0.0), 1.0).to_bits(), Relaxed);
        }
    }

    pub fn stop(&self, seconds: f32) {
        self.0.seconds.store(clean(seconds, f32::MAX).to_bits(), Relaxed);
        self.0.is_over.store(true, Relaxed);
    }
}

fn clean(value: f32, most: f32) -> f32 {
    if value.is_finite() { value.clamp(0.0, most) } else { 0.0 }
}

/// A tune being heard. The layers advance together, so they never drift apart.
pub(crate) struct Player {
    layers: Vec<Layer>,
    /// The volume of each layer now, on its way to the one that the game wants.
    gains: Vec<f32>,
    rate: f64,
    /// From 0 to 1: how much of the tune has come in, or is left.
    whole: f32,
    /// The samples around the one being heard, to go from the rate of the tune to the one of the card.
    near: [Frame; 4],
    between: f64,
    wanted: Arc<Wanted>,
}

impl Player {
    fn advance(&mut self, change: f32) {
        let mut sum = Frame::ZERO;
        for (i, (layer, gain)) in self.layers.iter_mut().zip(&mut self.gains).enumerate() {
            *gain = toward(*gain, self.wanted.volume(i), change);
            sum += layer.next() * *gain;
        }
        let end = if self.wanted.is_over.load(Relaxed) { 0.0 } else { 1.0 };
        self.whole = toward(self.whole, end, change);
        // A curve, and not a line: when two tunes cross, the middle does not sink.
        self.near.rotate_left(1);
        self.near[3] = sum * (self.whole * (2.0 - self.whole));
    }
}

fn toward(from: f32, to: f32, change: f32) -> f32 {
    from + (to - from).clamp(-change, change)
}

impl Sound for Player {
    fn process(&mut self, out: &mut [Frame], dt: f64, _: &Info) {
        let seconds = f32::from_bits(self.wanted.seconds.load(Relaxed));
        // At zero seconds the whole change fits in one sample.
        let change = (1.0 / (seconds * self.rate as f32)).min(1.0);
        for frame in out {
            self.between += self.rate * dt;
            while self.between >= 1.0 {
                self.between -= 1.0;
                self.advance(change);
            }
            let ([a, b, c, d], t) = (self.near, self.between as f32);
            let curve = b * 3.0 - c * 3.0 + d - a;
            *frame = b + (c - a + (a * 2.0 - b * 5.0 + c * 4.0 - d + curve * t) * t) * (t * 0.5);
        }
    }

    fn finished(&self) -> bool {
        self.wanted.is_over.load(Relaxed) && self.whole <= 0.0
    }
}

impl SoundData for Player {
    type Error = std::convert::Infallible;
    type Handle = ();

    fn into_sound(self) -> Result<(Box<dyn Sound>, ()), Self::Error> {
        Ok((Box::new(self), ()))
    }
}

/// One file, decoded in pieces of a few hundredths of a second.
struct Layer {
    bytes: Arc<[u8]>,
    length: u64,
    /// `None` if it cannot be read any more: then this layer is silent, and the others go on.
    reader: Option<Reader>,
    piece: Vec<Frame>,
    at: usize,
    /// Samples since the tune began.
    played: u64,
}

impl Layer {
    fn new(bytes: Arc<[u8]>, length: u64) -> Self {
        let reader = open(&bytes).ok().map(|(reader, ..)| reader);
        Self { bytes, length, reader, piece: Vec::new(), at: 0, played: 0 }
    }

    fn next(&mut self) -> Frame {
        if self.played == self.length {
            *self = Self {
                piece: std::mem::take(&mut self.piece),
                ..Self::new(self.bytes.clone(), self.length)
            };
            self.piece.clear();
        }
        self.played += 1;
        while self.at == self.piece.len() {
            self.at = 0;
            self.piece.clear();
            // A file that ends early waits in silence for the others.
            let Some(reader) = &mut self.reader else { return Frame::ZERO };
            if !reader.read(&mut self.piece) {
                self.reader = None;
            }
        }
        self.at += 1;
        self.piece[self.at - 1]
    }
}

struct Reader {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    samples: Vec<f32>,
}

impl Reader {
    /// Adds the next piece, that can be empty. `false` at the end of the file.
    fn read(&mut self, piece: &mut Vec<Frame>) -> bool {
        let Ok(Some(packet)) = self.format.next_packet() else { return false };
        if packet.track_id != self.track {
            return true;
        }
        // A damaged piece is skipped, as in any player.
        let Ok(audio) = self.decoder.decode(&packet) else { return true };
        let channels = audio.num_planes();
        audio.copy_to_vec_interleaved(&mut self.samples);
        piece.extend(
            self.samples.chunks_exact(channels.max(1)).map(|s| Frame::new(s[0], s[channels - 1])),
        );
        true
    }
}

/// With its sample rate and its length in samples.
fn open(bytes: &Arc<[u8]>) -> Result<(Reader, u32, u64), String> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes.clone())), Default::default());
    let format = symphonia::default::get_probe()
        .probe(&Default::default(), source, Default::default(), Default::default())
        .map_err(|e| e.to_string())?;
    let track = format.default_track(TrackType::Audio).ok_or("it has no audio")?;
    let Some(CodecParameters::Audio(audio)) = &track.codec_params else {
        return Err("its audio is of an unknown kind".into());
    };
    let channels = audio.channels.as_ref().map_or(0, |channels| channels.count());
    if !(1..=2).contains(&channels) {
        return Err(format!("it has {channels} channels, and can have 1 or 2"));
    }
    let rate =
        audio.sample_rate.filter(|rate| *rate > 0).ok_or("it does not say its sample rate")?;
    let length = track.num_frames.filter(|length| *length > 0).ok_or("it is empty")?;
    let decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio, &Default::default())
        .map_err(|e| e.to_string())?;
    let track = track.id;
    Ok((Reader { format, decoder, track, samples: Vec::new() }, rate, length))
}

#[cfg(test)]
mod tests {
    use kira::info::MockInfoBuilder;

    use super::*;

    const LOW: &[u8] = include_bytes!("music/440.ogg");
    const HIGH: &[u8] = include_bytes!("music/660.ogg");
    const SHORT: &[u8] = include_bytes!("music/short.ogg");
    const RATE: usize = 22_050;

    fn music(layers: &[&[u8]]) -> Music {
        Music::from_ogg(layers).expect("valid layers")
    }

    fn listen(player: &mut Player, samples: usize, rate: usize) -> Vec<f32> {
        let mut out = vec![Frame::ZERO; samples];
        for piece in out.chunks_mut(128) {
            player.process(piece, 1.0 / rate as f64, &MockInfoBuilder::new().build());
        }
        out.iter().map(|f| f.left).collect()
    }

    /// How much of a tone there is in some samples: its height.
    fn tone(samples: &[f32], hertz: f32, rate: usize) -> f32 {
        let (mut sin, mut cos) = (0.0, 0.0);
        for (i, sample) in samples.iter().enumerate() {
            let angle = std::f32::consts::TAU * hertz * i as f32 / rate as f32;
            sin += sample * angle.sin();
            cos += sample * angle.cos();
        }
        2.0 * sin.hypot(cos) / samples.len() as f32
    }

    #[test]
    fn it_knows_how_long_it_is() {
        assert!((music(&[LOW, HIGH]).seconds() - 2.0).abs() < 1e-4);
    }

    #[test]
    fn what_cannot_be_read_says_how_to_fix_it() {
        for (layers, says) in [
            (&[][..], "0 layers"),
            (&[LOW; 9][..], "9 layers"),
            (&[LOW, b"not music"][..], "layer 1"),
            (&[LOW, &LOW[..40]][..], "layer 1"),
            (&[LOW, SHORT][..], "layer 1 has 22050 samples"),
        ] {
            let error = Music::from_ogg(layers).err().expect("it is not valid").to_string();
            assert!(error.contains(says) && error.contains("OGG"), "{error}");
        }
    }

    #[test]
    fn each_layer_has_its_own_volume() {
        let (mut player, control) = music(&[LOW, HIGH]).start(&[1.0], 0.0);
        let heard = listen(&mut player, RATE / 2, RATE);
        let whole = tone(&heard[1000..], 440.0, RATE);
        assert!(whole > 0.2 && tone(&heard[1000..], 660.0, RATE) < whole * 0.02);
        control.set(&[0.5, 1.0], 0.0);
        let heard = listen(&mut player, RATE / 2, RATE);
        assert!((tone(&heard[1000..], 440.0, RATE) / whole - 0.5).abs() < 0.03);
        assert!((tone(&heard[1000..], 660.0, RATE) / whole - 1.0).abs() < 0.05);
    }

    #[test]
    fn it_begins_again_without_a_gap_and_always_in_the_same_place() {
        let (mut player, _control) = music(&[LOW]).start(&[1.0], 0.0);
        let heard = listen(&mut player, RATE * 6, RATE);
        // The first samples warm up the change of rate, so the first turn is left out.
        for i in RATE * 2 + 10..RATE * 4 - 10 {
            assert!((heard[i] - heard[i + RATE * 2]).abs() < 1e-3, "sample {i}");
        }
        for (i, piece) in heard[1000..].chunks(RATE / 50).enumerate() {
            assert!(piece.iter().any(|s| s.abs() > 0.2), "silence in piece {i}");
        }
    }

    #[test]
    fn it_sounds_at_the_same_pitch_in_any_card() {
        for rate in [44_100, 48_000] {
            let (mut player, _control) = music(&[LOW]).start(&[1.0], 0.0);
            let heard = listen(&mut player, rate, rate);
            assert!(tone(&heard[2000..], 440.0, rate) > 0.2, "{rate}");
        }
    }

    #[test]
    fn a_change_takes_the_time_it_was_given() {
        let (mut player, control) = music(&[LOW]).start(&[1.0], 1.0);
        let heard = listen(&mut player, RATE, RATE);
        let loud = |piece: &[f32]| piece.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
        let (begin, middle, end) =
            (loud(&heard[..500]), loud(&heard[10_000..11_000]), loud(&heard[21_000..]));
        assert!(begin < middle * 0.2 && middle < end, "{begin} {middle} {end}");
        control.stop(0.5);
        listen(&mut player, RATE / 4, RATE);
        assert!(!player.finished());
        listen(&mut player, RATE / 2, RATE);
        assert!(player.finished());
    }

    #[test]
    fn strange_numbers_are_silence() {
        let (mut player, _control) = music(&[LOW, HIGH]).start(&[f32::NAN, -3.0], f32::NAN);
        assert!(listen(&mut player, RATE / 4, RATE).iter().all(|s| *s == 0.0));
    }
}
