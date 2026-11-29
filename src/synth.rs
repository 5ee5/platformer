//! A tiny chiptune synthesizer: every sound effect and tune in the game is generated
//! here at startup, so there are no audio files. Pure Rust with no macroquad calls, so
//! it's fully testable.
//!
//! Sounds are built from tones: a square, triangle or noise wave with a volume envelope
//! (quick attack, a steady part, a release) and optionally a pitch slide. Effects are a
//! few tones each; the music is melody, bass and drum tracks written as note lists.
//! Output is 44.1 kHz mono, wrapped in a WAV file in memory for macroquad to load.
//! (44.1 kHz because that's what the audio mixer plays; any other rate would be
//! resampled crudely.)

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    /// Square wave with the given duty cycle (fraction of each cycle spent high).
    /// 0.5 is hollow, 0.25 and 0.125 thinner and brighter: the classic chip sounds.
    Square(f32),
    Triangle,
    /// Random values held for one "cycle" each, so the frequency sets how hissy or
    /// rumbly it sounds.
    Noise,
}

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub wave: Wave,
    /// Pitch at the start and end of the tone, in Hz; it slides between them.
    pub freq: (f32, f32),
    /// Seconds.
    pub start: f32,
    pub length: f32,
    pub volume: f32,
}

impl Tone {
    pub fn new(wave: Wave, freq: f32, start: f32, length: f32, volume: f32) -> Self {
        Tone { wave, freq: (freq, freq), start, length, volume }
    }

    pub fn slide(mut self, to: f32) -> Self {
        self.freq.1 = to;
        self
    }
}

/// Seconds of fade at the start and end of each tone, so notes don't click.
const ATTACK: f32 = 0.004;
const RELEASE: f32 = 0.03;

/// Mix tones into a buffer `length` seconds long.
pub fn render(tones: &[Tone], length: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (length * SAMPLE_RATE as f32).ceil() as usize];
    let mut noise = NoiseSource(0x1234_5678);
    for tone in tones {
        let first = (tone.start * SAMPLE_RATE as f32) as usize;
        let count = (tone.length * SAMPLE_RATE as f32) as usize;
        let mut phase = 0.0f32; // position within the current cycle, 0..1
        let mut held = noise.next();
        for i in 0..count {
            let Some(slot) = out.get_mut(first + i) else { break };
            let t = i as f32 / SAMPLE_RATE as f32;
            let progress = i as f32 / count as f32;
            let freq = tone.freq.0 + (tone.freq.1 - tone.freq.0) * progress;
            let value = match tone.wave {
                Wave::Square(duty) => {
                    if phase < duty {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Noise => held,
            };
            let envelope = (t / ATTACK).min(1.0) * ((tone.length - t) / RELEASE).clamp(0.0, 1.0);
            *slot += value * envelope * tone.volume;

            phase += freq / SAMPLE_RATE as f32;
            if phase >= 1.0 {
                phase -= 1.0;
                held = noise.next();
            }
        }
    }
    out
}

/// Deterministic pseudo-random values in [-1, 1] (xorshift).
struct NoiseSource(u32);

impl NoiseSource {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// Scale a buffer down if it's louder than `peak`, so mixing never clips.
fn limit(mut samples: Vec<f32>, peak: f32) -> Vec<f32> {
    let loudest = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if loudest > peak {
        let scale = peak / loudest;
        samples.iter_mut().for_each(|s| *s *= scale);
    }
    samples
}

/// Wrap samples (-1..1) in a 16-bit mono WAV file.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // bytes per second
    out.extend_from_slice(&2u16.to_le_bytes()); // bytes per sample frame
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

/// Frequency of a note by MIDI number (69 = A4 = 440 Hz).
fn midi_freq(note: u8) -> f32 {
    440.0 * 2f32.powf((note as f32 - 69.0) / 12.0)
}

/// MIDI number for a note name like "C5", "F#3" or "Bb2".
fn note_number(name: &str) -> u8 {
    let bytes = name.as_bytes();
    let base = match bytes[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => panic!("bad note {name}"),
    };
    let (accidental, octave_at) = match bytes.get(1) {
        Some(b'#') => (1, 2),
        Some(b'b') => (-1, 2),
        _ => (0, 1),
    };
    let octave: i32 = name[octave_at..].parse().unwrap_or_else(|_| panic!("bad note {name}"));
    (12 * (octave + 1) + base + accidental) as u8
}

// --- Sound effects ----------------------------------------------------------------------

/// The game's sound effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Jump,
    Land,
    Coin,
    Stomp,
    Death,
    Checkpoint,
    LevelComplete,
    Won,
    MenuMove,
    MenuStart,
}

pub const ALL_SFX: [Sfx; 10] = [
    Sfx::Jump,
    Sfx::Land,
    Sfx::Coin,
    Sfx::Stomp,
    Sfx::Death,
    Sfx::Checkpoint,
    Sfx::LevelComplete,
    Sfx::Won,
    Sfx::MenuMove,
    Sfx::MenuStart,
];

/// The samples for one effect.
pub fn sfx(effect: Sfx) -> Vec<f32> {
    use Wave::*;
    let sq = Square(0.25);
    let note = |name: &str| midi_freq(note_number(name));
    // A run of notes, one after another, each `step` seconds long.
    let arpeggio = |wave: Wave, names: &[&str], step: f32, last_length: f32, volume: f32| -> Vec<Tone> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let length = if i + 1 == names.len() { last_length } else { step };
                Tone::new(wave, note(n), i as f32 * step, length, volume)
            })
            .collect()
    };
    let (tones, length): (Vec<Tone>, f32) = match effect {
        Sfx::Jump => (vec![Tone::new(sq, 380.0, 0.0, 0.11, 0.35).slide(760.0)], 0.12),
        Sfx::Land => (vec![Tone::new(Noise, 900.0, 0.0, 0.08, 0.4).slide(250.0)], 0.09),
        Sfx::Coin => (arpeggio(sq, &["B5", "E6"], 0.06, 0.2, 0.3), 0.27),
        Sfx::Stomp => (
            vec![Tone::new(Square(0.5), 320.0, 0.0, 0.13, 0.35).slide(110.0), Tone::new(Noise, 1500.0, 0.0, 0.09, 0.3).slide(400.0)],
            0.14,
        ),
        Sfx::Death => (
            vec![Tone::new(Square(0.5), 520.0, 0.0, 0.6, 0.35).slide(55.0), Tone::new(Noise, 800.0, 0.0, 0.35, 0.3).slide(100.0)],
            0.62,
        ),
        Sfx::Checkpoint => (arpeggio(Triangle, &["C5", "E5", "G5", "C6"], 0.07, 0.25, 0.5), 0.48),
        Sfx::LevelComplete => {
            let mut tones = arpeggio(sq, &["G4", "C5", "E5", "G5", "C6"], 0.1, 0.5, 0.3);
            tones.extend(arpeggio(Triangle, &["C4", "E4", "G4", "C5", "E5"], 0.1, 0.5, 0.35));
            (tones, 0.92)
        }
        Sfx::Won => {
            let mut tones = arpeggio(sq, &["C5", "E5", "G5", "C6", "G5", "C6", "E6"], 0.12, 0.9, 0.3);
            tones.extend(arpeggio(Triangle, &["C3", "G3", "C4", "E4", "G4", "C5", "C4"], 0.12, 0.9, 0.4));
            (tones, 1.65)
        }
        Sfx::MenuMove => (vec![Tone::new(sq, 660.0, 0.0, 0.045, 0.2)], 0.05),
        Sfx::MenuStart => (arpeggio(sq, &["E5", "B5"], 0.05, 0.14, 0.25), 0.2),
    };
    limit(render(&tones, length), 0.9)
}

// --- Music --------------------------------------------------------------------------------

/// A looping tune: tracks of notes on a grid of eighth notes.
struct Song {
    bpm: f32,
    /// Each track: (wave, volume, notes). Notes are space-separated, one per eighth:
    /// a note name starts a note, "_" holds the previous note one eighth longer, "-" is
    /// silence, "|" is ignored (to mark bars). Drum tracks use "k" (kick), "s" (snare)
    /// and "h" (hi-hat) instead of note names.
    tracks: Vec<(Wave, f32, &'static str)>,
}

impl Song {
    fn eighth(&self) -> f32 {
        60.0 / self.bpm / 2.0
    }
}

/// Turn a song into samples. The length is exactly the grid length, so it loops in time.
///
/// Every track must end with a rest. The samples are then rotated (a loop has no real
/// start, so this changes nothing musically) so that the loop point sits in the middle
/// of that rest: the first and last bits of the buffer are silence. That matters because
/// macroquad's mixer (quad-snd 0.2) misplaces up to one audio buffer (~93 ms) of sound
/// each time a looped sound wraps around; with silence on both sides of the loop point,
/// the glitch is inaudible.
fn compose(song: &Song) -> Vec<f32> {
    let step = song.eighth();
    let mut tones = Vec::new();
    let mut steps = 0;
    for &(wave, volume, notes) in &song.tracks {
        let tokens: Vec<&str> = notes.split_whitespace().filter(|t| *t != "|").collect();
        steps = steps.max(tokens.len());
        for (i, &token) in tokens.iter().enumerate() {
            let start = i as f32 * step;
            match token {
                "_" | "-" => {}
                // Drums: short noise bursts with different pitch and length.
                "k" => tones.push(Tone::new(Wave::Noise, 300.0, start, 0.09, volume * 1.4).slide(60.0)),
                "s" => tones.push(Tone::new(Wave::Noise, 2500.0, start, 0.1, volume).slide(1200.0)),
                "h" => tones.push(Tone::new(Wave::Noise, 9000.0, start, 0.03, volume * 0.5)),
                name => {
                    let held = tokens[i + 1..].iter().take_while(|t| **t == "_").count();
                    let length = (held + 1) as f32 * step * 0.92; // a small gap between notes
                    tones.push(Tone::new(wave, midi_freq(note_number(name)), start, length, volume));
                }
            }
        }
    }
    let length = steps as f32 * step;
    let mut samples = render(&tones, length);
    samples.truncate((length * SAMPLE_RATE as f32) as usize);
    let half_rest = (step / 2.0 * SAMPLE_RATE as f32) as usize;
    samples.rotate_right(half_rest);
    limit(samples, 0.9)
}

/// Calm, slow and minor: dusk over the ruins.
fn dusk_song() -> Song {
    Song {
        bpm: 84.0,
        tracks: vec![
            (Wave::Triangle, 0.35, "E5 _ D5 _ C5 _ A4 _ | C5 _ D5 E5 _ _ - - | G5 _ E5 _ D5 _ C5 _ | D5 _ _ _ - - - - | E5 _ G5 _ A5 _ G5 E5 | D5 _ C5 _ D5 _ E5 _ | C5 _ A4 _ C5 _ D5 _ | A4 _ _ _ _ _ - -"),
            (Wave::Triangle, 0.35, "A2 _ A2 _ E2 _ E2 _ | F2 _ F2 _ G2 _ G2 _ | C3 _ C3 _ G2 _ G2 _ | D3 _ D3 _ E2 _ E2 _ | A2 _ A2 _ C3 _ C3 _ | F2 _ F2 _ G2 _ G2 _ | A2 _ A2 _ E2 _ E2 _ | A2 _ A2 _ A2 _ - -"),
            (Wave::Noise, 0.08, "- - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h -"),
        ],
    }
}

/// Bright, bouncy and major: a sunny beach.
fn beach_song() -> Song {
    Song {
        bpm: 120.0,
        tracks: vec![
            (Wave::Square(0.25), 0.18, "C5 E5 G5 E5 A5 G5 E5 C5 | D5 F5 A5 F5 G5 _ - G4 | C5 E5 G5 C6 B5 G5 E5 G5 | A5 _ G5 _ F5 E5 D5 - | E5 G5 C6 G5 A5 G5 E5 C5 | F5 A5 C6 A5 G5 _ E5 - | D5 E5 F5 G5 A5 B5 C6 - | C6 _ G5 _ C5 _ - -"),
            (Wave::Triangle, 0.4, "C3 _ G2 _ C3 _ G2 _ | D3 _ A2 _ G2 _ B2 _ | C3 _ G2 _ E3 _ G2 _ | F2 _ C3 _ G2 _ G2 _ | C3 _ G2 _ A2 _ E2 _ | F2 _ C3 _ G2 _ E2 _ | F2 _ G2 _ A2 _ B2 _ | C3 _ G2 _ C3 _ - -"),
            (Wave::Noise, 0.12, "k h s h k h s h | k h s h k h s h | k h s h k h s h | k h s h k h s h | k h s h k h s h | k h s h k h s h | k h s h k h s h | k h s h k k s -"),
        ],
    }
}

/// Low, tense and driving: deep in the lava caves.
fn lava_song() -> Song {
    Song {
        bpm: 132.0,
        tracks: vec![
            (Wave::Square(0.5), 0.15, "E4 _ F4 _ E4 _ - B3 | E4 _ G4 _ F4 _ E4 - | B4 _ C5 _ B4 _ A4 G4 | F4 _ E4 _ _ _ - - | E5 _ D5 _ C5 _ B4 _ | C5 _ B4 _ A4 _ G4 _ | F4 _ G4 _ F4 _ E4 _ | E4 _ _ _ F4 _ E4 -"),
            (Wave::Square(0.125), 0.16, "E2 E2 E2 E2 E2 E2 F2 E2 | E2 E2 E2 E2 E2 E2 F2 E2 | E2 E2 E2 E2 E2 E2 F2 E2 | E2 E2 E2 E2 E2 E2 F2 E2 | C2 C2 C2 C2 C2 C2 D2 C2 | C2 C2 C2 C2 C2 C2 D2 C2 | D2 D2 D2 D2 D2 D2 F2 D2 | E2 E2 E2 E2 F2 F2 E2 -"),
            (Wave::Noise, 0.12, "k - s - k k s - | k - s - k k s - | k - s - k k s - | k - s - k k s - | k - s - k k s - | k - s - k k s - | k - s - k k s - | k - s - k s s -"),
        ],
    }
}

/// Airy and floating, with a lift from the raised fourth (lydian): high above the clouds.
fn sky_song() -> Song {
    Song {
        bpm: 100.0,
        tracks: vec![
            (Wave::Triangle, 0.32, "D5 _ F#5 _ A5 _ G#5 _ | A5 _ _ _ E5 _ - - | F#5 _ E5 _ D5 _ C#5 _ | B4 _ _ _ - - - - | D5 _ F#5 _ A5 _ B5 _ | C#6 _ B5 _ A5 _ G#5 _ | A5 _ F#5 _ E5 _ C#5 _ | D5 _ _ _ _ _ - -"),
            (Wave::Square(0.125), 0.1, "D4 A4 D5 A4 D4 A4 D5 A4 | A3 E4 A4 E4 A3 E4 A4 E4 | B3 F#4 B4 F#4 B3 F#4 B4 F#4 | G3 D4 G4 D4 G3 D4 G4 - | D4 A4 D5 A4 D4 A4 D5 A4 | E4 B4 E5 B4 E4 B4 E5 B4 | A3 E4 A4 E4 A3 E4 A4 E4 | D4 A4 D5 A4 D4 A4 D5 -"),
            (Wave::Triangle, 0.35, "D3 _ _ _ D3 _ _ _ | A2 _ _ _ A2 _ _ _ | B2 _ _ _ B2 _ _ _ | G2 _ _ _ G2 _ _ _ | D3 _ _ _ D3 _ _ _ | E3 _ _ _ E3 _ _ _ | A2 _ _ _ A2 _ _ _ | D3 _ _ _ D3 _ - -"),
            (Wave::Noise, 0.07, "- - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h - | - - h - - - h -"),
        ],
    }
}

/// The looping tune for each scene, in scene order: dusk ruins, beach, lava caves, sky
/// city.
pub fn music() -> [Vec<f32>; 4] {
    [compose(&dusk_song()), compose(&beach_song()), compose(&lava_song()), compose(&sky_song())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_map_to_the_right_pitches() {
        assert_eq!(note_number("A4"), 69);
        assert_eq!(note_number("C4"), 60);
        assert_eq!(note_number("F#3"), 54);
        assert_eq!(note_number("Bb2"), 46);
        assert!((midi_freq(69) - 440.0).abs() < 1e-3);
        assert!((midi_freq(81) - 880.0).abs() < 1e-2);
    }

    #[test]
    fn wav_header_is_valid_16_bit_mono() {
        let bytes = wav(&[0.0, 0.5, -0.5, 1.0]);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), SAMPLE_RATE);
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 8, "4 samples x 2 bytes");
        assert_eq!(bytes.len(), 44 + 8);
    }

    #[test]
    fn wavs_decode_the_way_the_game_loads_them() {
        // quad-snd (macroquad's audio) decodes with audrey; make sure that reads our
        // WAVs back as the same samples.
        let samples = sfx(Sfx::Coin);
        let mut reader = audrey::Reader::new(std::io::Cursor::new(wav(&samples))).unwrap();
        assert_eq!(reader.description().sample_rate(), SAMPLE_RATE);
        let decoded: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
        assert_eq!(decoded.len(), samples.len());
        for (a, b) in decoded.iter().zip(&samples) {
            assert!((a - b).abs() < 1e-3);
        }
    }

    #[test]
    fn every_effect_is_audible_and_never_clips() {
        for effect in ALL_SFX {
            let s = sfx(effect);
            assert!(!s.is_empty(), "{effect:?}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak <= 0.9 + 1e-6, "{effect:?} peak {peak}");
            assert!(s.len() < SAMPLE_RATE as usize * 2, "{effect:?} should be short");
        }
    }

    #[test]
    fn synthesis_is_deterministic() {
        assert_eq!(sfx(Sfx::Death), sfx(Sfx::Death));
    }

    #[test]
    fn music_loops_cleanly() {
        for (i, tune) in music().iter().enumerate() {
            let seconds = tune.len() as f32 / SAMPLE_RATE as f32;
            assert!((8.0..30.0).contains(&seconds), "tune {i} is {seconds} s");
            let peak = tune.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.1 && peak <= 0.9 + 1e-6, "tune {i} peak {peak}");
            // The loop point: at least 100 ms of near-silence on both sides of it (see
            // compose for why).
            let edge = (0.1 * SAMPLE_RATE as f32) as usize;
            let loudest_edge = tune[..edge].iter().chain(&tune[tune.len() - edge..]).fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(loudest_edge < 0.01, "tune {i} isn't silent around its loop point ({loudest_edge})");
        }
    }

    #[test]
    fn tracks_in_a_song_have_equal_length() {
        for song in [dusk_song(), beach_song(), lava_song(), sky_song()] {
            let lengths: Vec<usize> = song.tracks.iter().map(|(_, _, n)| n.split_whitespace().filter(|t| *t != "|").count()).collect();
            assert!(lengths.iter().all(|&l| l == lengths[0]), "track lengths differ: {lengths:?}");
            assert_eq!(lengths[0] % 8, 0, "whole bars of eighths");
            for (_, _, notes) in &song.tracks {
                assert_eq!(notes.split_whitespace().last(), Some("-"), "every track must end with a rest");
            }
        }
    }
}
