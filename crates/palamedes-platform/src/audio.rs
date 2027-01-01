//! Plays sounds, on PC and web. Without a sound card the game goes on in silence.

use std::io::Cursor;

use kira::backend::Backend;
use kira::sound::PlaybackState;
use kira::sound::static_sound::{StaticSoundData, StaticSoundHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend};

use crate::music::Control;
use crate::{Music, PlatformError};

/// How many times the same sound can be heard at once.
const MOST_AT_ONCE: usize = 4;

/// A sound in memory, ready to be played. Cloning it does not copy the audio.
#[derive(Clone)]
pub struct Sound(StaticSoundData);

impl Sound {
    /// From the bytes of a WAV file without compression.
    pub fn from_wav(bytes: &[u8]) -> Result<Self, PlatformError> {
        let data = StaticSoundData::from_media_source(Cursor::new(bytes.to_vec()))
            .map_err(|e| PlatformError::Sound(e.to_string()))?;
        if data.frames.is_empty() {
            return Err(PlatformError::Sound("it is empty".into()));
        }
        Ok(Self(data))
    }

    /// The same for all its clones, and different for any other sound.
    fn key(&self) -> usize {
        self.0.frames.as_ptr() as usize
    }
}

/// Where a game plays its sounds. The default one is silent, for tests.
#[derive(Default)]
pub struct Audio {
    /// `None` until it starts, and if there is no sound card.
    player: Option<Player<DefaultBackend>>,
    was_started: bool,
    /// The music that was asked for before the sound could start, and its volumes.
    waiting: Option<(Music, Vec<f32>)>,
}

impl Audio {
    /// `volume` goes from 0 to 1, that is the sound as it was recorded.
    ///
    /// The same sound is heard once per frame and up to four times at once: the rest are left out,
    /// because together they would only be louder.
    pub fn play(&mut self, sound: &Sound, volume: f32) {
        if let Some(player) = &mut self.player {
            player.play(sound, volume);
        }
    }

    /// The music that is heard from now on, and the volume of each of its layers, from 0 to 1. The
    /// layers without a volume are silent. At the end it begins again.
    ///
    /// It can be called in every tick. If that music is already being heard, it goes on, and its
    /// layers go to their new volumes. If not, it comes in from the beginning while the other one
    /// goes out. Going from silence to the whole volume takes `seconds`.
    pub fn play_music(&mut self, music: &Music, volumes: &[f32], seconds: f32) {
        if let Some(player) = &mut self.player {
            player.play_music(music, volumes, seconds);
        } else if !self.was_started {
            self.waiting = Some((music.clone(), volumes.to_vec()));
        }
    }

    /// The music goes out in `seconds`.
    pub fn stop_music(&mut self, seconds: f32) {
        self.waiting = None;
        if let Some(player) = &mut self.player {
            player.stop_music(seconds);
        }
    }

    /// Only the first call does something. Browsers want it after the player does something.
    pub(crate) fn start(&mut self) {
        if std::mem::replace(&mut self.was_started, true) {
            return;
        }
        match AudioManager::new(AudioManagerSettings::default()) {
            Ok(manager) => self.player = Some(Player::new(manager)),
            // On web there is nowhere to write it.
            Err(e) => eprintln!("There will be no sound: {e}. Check the sound card"),
        }
        if let Some((music, volumes)) = self.waiting.take() {
            self.play_music(&music, &volumes, 0.0);
        }
    }

    pub(crate) fn start_frame(&mut self) {
        if let Some(player) = &mut self.player {
            player.start_frame();
        }
    }
}

struct Player<B: Backend> {
    manager: AudioManager<B>,
    /// With the key of each sound.
    playing: Vec<(usize, StaticSoundHandle)>,
    /// The keys of what started in this frame.
    started: Vec<usize>,
    /// The music that is coming in or being heard. The one that goes out ends on its own.
    music: Option<(Music, Control)>,
}

impl<B: Backend> Player<B> {
    fn new(manager: AudioManager<B>) -> Self {
        Self { manager, playing: Vec::new(), started: Vec::new(), music: None }
    }

    fn start_frame(&mut self) {
        self.started.clear();
        self.playing.retain(|(_, handle)| handle.state() != PlaybackState::Stopped);
    }

    fn play(&mut self, sound: &Sound, volume: f32) {
        let key = sound.key();
        let at_once = self.playing.iter().filter(|(other, _)| *other == key).count();
        // `is_finite` also leaves out what is not a number.
        let is_heard = volume.is_finite() && volume > 0.0;
        if !is_heard || self.started.contains(&key) || at_once >= MOST_AT_ONCE {
            return;
        }
        let volume = Decibels(20.0 * volume.min(1.0).log10());
        // It only fails with too many sounds at once, and then one more would not be noticed.
        if let Ok(handle) = self.manager.play(sound.0.volume(volume)) {
            self.playing.push((key, handle));
            self.started.push(key);
        }
    }

    fn play_music(&mut self, music: &Music, volumes: &[f32], seconds: f32) {
        if let Some((heard, control)) = &self.music
            && heard.is(music)
        {
            return control.set(volumes, seconds);
        }
        self.stop_music(seconds);
        let (player, control) = music.start(volumes, seconds);
        // If there is no room for one more, it is tried again in the next call.
        if self.manager.play(player).is_ok() {
            self.music = Some((music.clone(), control));
        }
    }

    fn stop_music(&mut self, seconds: f32) {
        if let Some((_, control)) = self.music.take() {
            control.stop(seconds);
        }
    }
}

#[cfg(test)]
mod tests {
    use kira::backend::mock::{MockBackend, MockBackendSettings};

    use super::*;

    const RATE: u32 = 8_000;

    /// `samples` of 16 bits, in one channel.
    fn wav(samples: u32) -> Vec<u8> {
        let size = samples * 2;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + size).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        bytes.extend([1_u16, 1].map(u16::to_le_bytes).concat());
        bytes.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
        bytes.extend([2_u16, 16].map(u16::to_le_bytes).concat());
        bytes.extend(b"data");
        bytes.extend(size.to_le_bytes());
        bytes.extend((0..samples).flat_map(|_| 16_384_i16.to_le_bytes()));
        bytes
    }

    fn sound(samples: u32) -> Sound {
        Sound::from_wav(&wav(samples)).expect("a valid WAV")
    }

    fn player() -> Player<MockBackend> {
        let settings = AudioManagerSettings {
            backend_settings: MockBackendSettings { sample_rate: RATE },
            ..Default::default()
        };
        Player::new(AudioManager::new(settings).expect("the test backend always starts"))
    }

    #[test]
    fn a_wav_keeps_its_length_and_its_samples() {
        let Sound(data) = sound(800);
        assert_eq!((data.sample_rate, data.frames.len()), (RATE, 800));
        assert!(data.frames.iter().all(|f| (f.left - 0.5).abs() < 0.001 && f.left == f.right));
    }

    #[test]
    fn what_is_not_a_sound_says_how_to_fix_it() {
        let whole = wav(10);
        for bytes in [&b""[..], b"not a sound at all", &whole[..20], &wav(0)] {
            let error = Sound::from_wav(bytes).err().expect("it is not a sound").to_string();
            assert!(error.contains("WAV"), "{error}");
        }
    }

    #[test]
    fn the_same_sound_is_heard_once_per_frame() {
        let mut player = player();
        let (one, other) = (sound(100), sound(100));
        player.play(&one, 1.0);
        player.play(&one.clone(), 1.0);
        player.play(&other, 1.0);
        assert_eq!(player.playing.len(), 2);
        player.start_frame();
        player.play(&one, 1.0);
        assert_eq!(player.playing.len(), 3);
    }

    #[test]
    fn many_of_the_same_sound_leave_room_when_they_end() {
        let mut player = player();
        let (one, other) = (sound(1000), sound(1000));
        for _ in 0..MOST_AT_ONCE * 2 {
            player.start_frame();
            player.play(&one, 1.0);
        }
        assert_eq!(player.playing.len(), MOST_AT_ONCE);
        player.play(&other, 1.0);
        assert_eq!(player.playing.len(), MOST_AT_ONCE + 1);
        for _ in 0..20 {
            player.manager.backend_mut().on_start_processing();
            player.manager.backend_mut().process();
        }
        player.start_frame();
        assert_eq!(player.playing.len(), 0);
    }

    #[test]
    fn a_volume_that_cannot_be_heard_plays_nothing() {
        let mut player = player();
        for volume in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            player.play(&sound(100), volume);
        }
        assert_eq!(player.playing.len(), 0);
    }

    fn music() -> Music {
        Music::from_ogg(&[include_bytes!("music/440.ogg")]).expect("valid music")
    }

    fn pass(player: &mut Player<MockBackend>) {
        for _ in 0..40 {
            player.manager.backend_mut().on_start_processing();
            player.manager.backend_mut().process();
        }
    }

    #[test]
    fn asking_for_the_same_music_again_does_not_begin_it_again() {
        let mut player = player();
        let (one, other) = (music(), music());
        for _ in 0..10 {
            player.play_music(&one.clone(), &[1.0], 0.0);
            pass(&mut player);
        }
        assert_eq!(player.manager.main_track().num_sounds(), 1);
        player.play_music(&other, &[1.0], 100.0);
        pass(&mut player);
        assert_eq!(
            player.manager.main_track().num_sounds(),
            2,
            "one goes out and the other comes in"
        );
    }

    #[test]
    fn the_music_that_stops_leaves_its_room() {
        let mut player = player();
        player.play_music(&music(), &[1.0], 0.0);
        pass(&mut player);
        player.stop_music(0.0);
        pass(&mut player);
        player.manager.backend_mut().on_start_processing();
        assert_eq!(player.manager.main_track().num_sounds(), 0);
    }

    #[test]
    fn the_music_asked_for_before_the_first_key_waits() {
        let mut audio = Audio::default();
        audio.play_music(&music(), &[0.5], 1.0);
        assert!(audio.waiting.as_ref().is_some_and(|(_, volumes)| volumes == &[0.5]));
        audio.stop_music(1.0);
        assert!(audio.waiting.is_none());
    }

    #[test]
    fn without_starting_it_is_silent() {
        Audio::default().play(&sound(100), 1.0);
    }
}
