# MusicMaker

A Windows app that composes complete, original songs from a genre, a purpose, a tempo and a seed. You choose the instruments, type lyrics for a built-in singer, and export the result as MP4 or OGG.

Everything runs on your computer. The app is one `.exe` with no installer, and it needs no internet connection.

## Using it

1. **Set up the song.** Choose one of 22 genres, one of 13 functions (performance, dance, movie, video game, trailer, study and so on) and a tempo. *Tempo changes* sets how much the speed moves between sections, or leaves it to the seed. Length, key and scale are optional.
2. **Seed it.** Type any word or number, or press *Randomize*. The same seed and settings always give the same song.
3. **Read the song frame.** Each card shows the formulas the seed selected for form, harmony, groove, melody, bass, accompaniment and arrangement. *Re-roll* replaces one of them and keeps the rest. *Tempo by section* shows the speed of every section; drag or type to change one. *Appeal check* shows which rules of appealing music the song keeps.
4. **Choose instruments.** The app calls a band that suits the genre, the purpose and the notes. *Shuffle instruments* calls another one, and every instrument list starts with those that suit the song. Each part has an instrument, volume, pan, space and brightness. Changes are heard within a few seconds, without stopping playback. *Add an instrument* puts another part on top: a harmony, a doubled part, a drone, an ostinato, stabs, runs, an inner line or extra percussion, for the whole song or only some sections.
5. **Add vocals.** Type lyrics under `[Verse]`, `[Chorus]`, `[Pre-chorus]` or `[Bridge]`. The app works out the pronunciation, fits syllables to the melody and tunes the voice. There are four singers, eight presets, and controls for size, breath, brightness, power, growl, pitch accuracy, glide, vibrato, diction, sustain, double tracking and harmony.
   *Effects* on the same tab add auto-tune, a vocoder, studio polish, filter, distortion, chorus and other movement, a rhythm gate, echo and reverb. Start from one of 18 presets or switch on what you like, for the whole song or only the choruses. *Try* suggests the combination often heard in the genre.
6. **Export.** MP4 with an animated visualiser and lyrics, MP4 with audio only, or OGG. Songs made for video games loop seamlessly.

Projects are saved as small `.mmsong` files. A project that uses your own instruments refers to their files. To move it to another computer, put those files in the same folder as the project.

### Your own instruments

*Add files* and *Add a folder* on the Instruments tab, or dropping files on the window, bring in:

- SoundFonts (`.sf2`, `.sf3`): every preset becomes an instrument, and drum presets become kits
- SFZ instruments (`.sfz`)
- single samples (`.wav`, `.flac`, `.ogg`): the pitch is read from the file or its name, or detected from the sound
- folders of samples: note names such as `Piano_C3.wav` make one playable instrument, and drum names such as `kick` and `snare` make a kit

They are remembered for next time and appear at the top of every instrument list. SFZ and SoundFont files work through their samples, key ranges, velocity layers, tuning, loops, volume and release. Their filters and modulation are not used. VST plug-ins are not supported.

| Key | Action |
| --- | --- |
| Space | Play or pause |
| Home | Back to the start |
| Ctrl+S, Ctrl+O | Save or open a project |

## How it makes music

[docs/THEORY.md](docs/THEORY.md) explains the formulas and how a seed drives them. [docs/APPEAL.md](docs/APPEAL.md) lists the rules of appealing music that every song is checked against, with the research behind them.

## Limits worth knowing

- Seeds from version 2.2 keep their notes in 2.3 but get new instruments. Seeds from before 2.2 give a different song. Saved projects keep the instruments they were saved with.
- The appeal rules describe what listeners have in common. They cannot tell whether you will like a song.
- The singer pronounces English. Unknown words are pronounced by spelling rules. If one sounds wrong, spell it the way it sounds.
- The voices are synthetic. Slower lines with about as many syllables as the app suggests are the clearest.
- Windows may show a SmartScreen warning the first time, because the program is not code-signed.

## Building

On Linux, with Rust and `mingw-w64` installed:

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu --bin MusicMaker
```

The program is written to `target/x86_64-pc-windows-gnu/release/MusicMaker.exe`. `cargo test` runs the checks. The scripts in `tools/` rebuild the sound and voice banks from their public sources.

## Credits

The included samples, speech recordings, dictionary, encoders, font and the song statistics are listed with their licences in [THIRD_PARTY.txt](THIRD_PARTY.txt), which the app also shows under *Credits*. MP4 export uses the AAC and H.264 formats, which may need patent licences if you distribute the app commercially.
