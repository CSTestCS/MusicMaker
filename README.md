# MusicMaker

A Windows app that composes complete, original songs from a genre, a purpose, a tempo and a seed. You choose the instruments, type lyrics for a built-in singer, and export the result as MP4 or OGG.

Everything runs on your computer. The app is one `.exe` with no installer, and it needs no internet connection.

## Using it

1. **Set up the song.** Choose one of 22 genres, one of 13 functions (performance, dance, movie, video game, trailer, study and so on) and a tempo. Length, key and scale are optional.
2. **Seed it.** Type any word or number, or press *Randomize*. The same seed and settings always give the same song.
3. **Read the song frame.** Each card shows the formulas the seed selected for form, harmony, groove, melody, bass, accompaniment and arrangement. *Re-roll* replaces one of them and keeps the rest.
4. **Choose instruments.** Each part has an instrument, volume, pan, space and brightness. Changes are heard within a few seconds, without stopping playback.
5. **Add vocals.** Type lyrics under `[Verse]`, `[Chorus]`, `[Pre-chorus]` or `[Bridge]`. The app works out the pronunciation, fits syllables to the melody and tunes the voice. There are four singers, eight presets, and controls for size, breath, brightness, power, growl, pitch correction, glide, vibrato, diction, sustain, double tracking and harmony.
6. **Export.** MP4 with an animated visualiser and lyrics, MP4 with audio only, or OGG. Songs made for video games loop seamlessly.

Projects are saved as small `.mmsong` files.

| Key | Action |
| --- | --- |
| Space | Play or pause |
| Home | Back to the start |
| Ctrl+S, Ctrl+O | Save or open a project |

## How it makes music

[docs/THEORY.md](docs/THEORY.md) explains the formulas and how a seed drives them.

## Limits worth knowing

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

The included samples, speech recordings, dictionary, encoders and font are listed with their licences in [THIRD_PARTY.txt](THIRD_PARTY.txt), which the app also shows under *Credits*. MP4 export uses the AAC and H.264 formats, which may need patent licences if you distribute the app commercially.
