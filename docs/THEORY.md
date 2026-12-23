# How MusicMaker composes

No finished phrases, loops or chord sheets are stored in the app. Every song is worked out from rules, and the seed decides which rules apply and how.

## From seed to song

1. The seed text is hashed together with the genre and the function. The same seed is therefore a different song in Jazz than in Techno.
2. The hash creates a *personality*: adventurousness, density, syncopation, repetition, leaps, space, ornament, drama, register, and a personal taste for each kind of chord-root movement. Values are pushed towards the extremes on purpose, because average values make songs sound alike.
3. Each of the seven modules gets its own random stream, derived from the hash, its name and a re-roll counter. That is why one module can be re-rolled while the others stay as they are.

Genres and functions only contain weightings (for example "triplet swing 80%, clave 10%"). They steer the modules and never contain music.

## The modules

**Form.** A template is chosen for the function: verse-chorus and AABA songs, DJ-style builds and drops, film arcs, loops, trailers, jingles. The seed can add a twist, such as dropping the intro, swapping the bridge for a solo, or a breakdown before the last chorus. Section lengths are fitted to the target duration at the chosen tempo.

**Harmony.** Progressions come from one of several generators:
- functional grammar (tonic, predominant, dominant), with open and closed phrase endings
- loops grown from weighted root motion
- twelve-bar blues
- ii–V chains through a seeded route of keys
- modal vamps built on the mode's characteristic note
- pedal points
- historical schemata such as the Romanesca, the circle of fifths and the passamezzo antico

Substitution rules may follow: secondary dominants, borrowed chords, tritone substitution, chromatic mediants, the Neapolitan, inversions and suspensions. Voicings are chosen by finding the smoothest path through all possible voicings, avoiding parallel fifths and octaves where the style calls for it.

**Groove.** One accent signature is computed for the whole song from the metrical grid, a Euclidean or clave timeline and the seed's syncopation. Drums, bass, chords and melody all read it, so they lock together. Swing, fills and percussion patterns build on it.

**Melody.** Short motifs are built from a rhythm vocabulary and a contour. They are developed by sequence, inversion, retrograde, fragmentation and new endings, and arranged as sentences, periods or call and response. Strong beats land on chord tones, leaps are answered by steps in the other direction, and phrases leave room to breathe. Several candidates are written and a critic keeps the best. Counter-melodies answer in the gaps, or move against the lead.

**Bass and accompaniment.** Bass styles include walking, tumbao, 808, off-beat, octave, dub and riff. Chord figures include Alberti, montuno, skank, Charleston, strum and gate. The hook can use a different style from the verse.

**Arrangement.** Energy opens and closes layers in a seeded order, with risers, impacts and breakdowns at the section borders.

## The singer

Lyrics are turned into sounds with a pronunciation dictionary, and with spelling rules for unknown words. Lines are matched to phrases and syllables to notes, so that stressed syllables fall on strong beats and extra notes become melismas. The voice is built from recorded transitions between speech sounds, which are stretched to the notes and driven by a pulse that follows the melody.

## How the results are checked

The tests in `tests/` compose thousands of songs and check that:
- every genre and function combination is valid
- strong beats carry chord tones and large leaps are balanced
- the same seed gives the same song, and re-rolling a module leaves the others alone
- in batches of 100 songs with one genre and function, no two songs share a hook or are near copies in form, harmony, rhythm and melody
- every genre, instrument and voice preset produces clean, correctly levelled sound, and every export format is complete
