# How MusicMaker composes

No finished phrases, loops or chord sheets are stored in the app. Every song is worked out from rules, and the seed decides which rules apply and how.

## From seed to song

1. The seed text is hashed together with the genre and the function. The same seed is therefore a different song in Jazz than in Techno.
2. The hash creates a *personality*: adventurousness, density, syncopation, repetition, leaps, space, ornament, drama, register, and a personal taste for each kind of chord-root movement. Values are pushed towards the extremes on purpose, because average values make songs sound alike.
3. Each of the seven modules gets its own random stream, derived from the hash, its name and a re-roll counter. That is why one module can be re-rolled while the others stay as they are.

Genres and functions only contain weightings (for example "triplet swing 80%, clave 10%"). They steer the modules and never contain music.

## One song, not several

The sections of a song are variations of one idea, not separate pieces:

- **One progression.** The first section's chords are the core. Other sections use the same chords, enter them from the middle, change the ending, or trade one chord for its relative. A pre-chorus turns the same chords towards the dominant. Only a middle section sometimes brings chords of its own, at the speed the song has set.
- **One tune family.** Later melodies nearly always keep the rhythm, the opening or the outline of the first one and change the rest.
- **One groove.** The kick and snare pattern stays. Quiet sections thin it out and full ones add cymbals. The bass and chord patterns in a hook are the same as in the verse or a close, busier relative.
- **A steady floor.** Once bass and drums are in, they stay, apart from one breather in some songs. Dance music may still drop its drums in a breakdown.
- **Overlapping borders.** One or two parts change at a time. The rest wait until the middle of the section or play on, and colours fade in and out. The bass often walks into the next section and the melody often starts just before it.

Contrast comes from energy, register, layers and the tune.

## The modules

**Form.** A template is chosen for the function: verse-chorus and AABA songs, DJ-style builds and drops, film arcs, loops, trailers, jingles. The seed can add a twist, such as dropping the intro, swapping the bridge for a solo, or a breakdown before the last chorus. When there is room, verses and hooks become longer before any section is added. Other templates are strophic, *terminally climactic* (the song ends on a new, bigger section instead of another chorus) or *cumulative* (parts enter one by one). Repeats are varied: a second verse may be shorter, the last hook may be twice as long, and the last hook always carries the most energy. Section lengths are fitted to the target duration at the chosen tempo.

**Tempo.** Part of the form. The seed decides whether a song keeps one speed or moves with its sections: slightly faster hooks and lead-ins that hold back, usually by a few percent. Large changes, such as a bridge at another speed, come from the seed only in film, trailer and classical music, and otherwise only when you choose *Dramatic*. Changes fall on section borders, with a short glide unless that is turned off, and many endings slow down. Dance music mostly stays steady and film music moves the most. Any section can be set by hand, which never changes the notes.

**Harmony.** Progressions come from one of several generators:
- functional grammar (tonic, predominant, dominant), with open and closed phrase endings
- loops grown from weighted root motion
- twelve-bar blues
- ii–V chains through a seeded route of keys
- modal vamps built on the mode's characteristic note
- pedal points
- historical schemata such as the Romanesca, the circle of fifths and the passamezzo antico
- neo-Riemannian chains, where each chord keeps two notes of the last one and moves the third by a step
- the rule of the octave, which harmonises a bass line that walks along the scale

Substitution rules may follow: secondary dominants, borrowed chords, tritone substitution, chromatic mediants, the Neapolitan, inversions and suspensions. Chords may change faster in the lead-in to a hook, and a deceptive cadence can delay the ending. Voicings are chosen by finding the smoothest path through all possible voicings, avoiding parallel fifths and octaves where the style calls for it.

**Groove.** One accent signature is computed for the whole song from the metrical grid, a Euclidean or clave timeline and the seed's syncopation. Drums, bass, chords and melody all read it, so they lock together. Swing, fills and percussion patterns build on it, and now and then a bridge switches to a half-time feel.

**Melody.** Short motifs are built from a rhythm vocabulary and a contour. They are developed by sequence, inversion, retrograde, fragmentation, stretching, compression and new endings, and arranged as sentences, periods or call and response. Strong beats land on chord tones, leaps are answered by steps in the other direction, and phrases leave room to breathe. Bridges and other contrasting sections grow out of an earlier motif, so the song stays one piece. Hooks lean towards the shape found in tunes that get stuck in people's heads: a first phrase that rises, a second that falls, and one distinctive leap. The highest note is saved for the last hook. Several candidates are written and a critic keeps the best. Counter-melodies answer in the gaps, move against the lead, or imitate it as a canon.

**Bass and accompaniment.** Bass styles include walking, tumbao, 808, off-beat, octave, dub and riff. Chord figures include Alberti, montuno, skank, Charleston, strum and gate. The hook can use a busier relative of the verse's style.

**Arrangement.** Energy opens and closes layers in a seeded order, with risers, impacts and breakdowns at the section borders. The first hook can hold a layer back so that the last one is fuller, some parts enter halfway through a section, and the band can stop for a moment before a hook.

**Added parts.** An instrument you add gets its own part, worked out from the song: a harmony in the key under the melody, a doubled part, a drone, or a pattern that reads the same chords and accents as everything else.

## Where the structure rules come from

Some of the weightings follow published findings:

- Tempo changes in Billboard Hot 100 songs fall mostly on section borders, choruses are often slightly faster, and large shifts are rare (Carter and von Appen, *Intégral* 38, 2025).
- Pop songs tend to repeat early and keep new material between about 15 and 35 percent (Dai, Zhang and Dannenberg, [arXiv 2209.00182](https://arxiv.org/abs/2209.00182), 2022).
- Tunes that get stuck in people's heads favour common overall shapes with a few unusual leaps (Jakubowski and others, 2017).
- Terminally climactic form was described by Brad Osborn, and cumulative form by Mark Spicer.

## The singer

Lyrics are turned into sounds with a pronunciation dictionary, and with spelling rules for unknown words. Lines are matched to phrases and syllables to notes, so that stressed syllables fall on strong beats and extra notes become melismas. The voice is built from recorded transitions between speech sounds, which are stretched to the notes and driven by a pulse that follows the melody.

## How the results are checked

The tests in `tests/` compose thousands of songs and check that:
- every genre and function combination is valid
- strong beats carry chord tones and large leaps are balanced
- the same seed gives the same song, and re-rolling a module leaves the others alone
- in batches of 100 songs with one genre and function, no two songs share a hook or are near copies in form, harmony, rhythm and melody
- neighbouring sections share most of their chords, rhythms and parts, and the finished sound changes little more at a border than inside a section, while hooks still lift
- hooks repeat early, new material stays in proportion, and the highest note falls in the last hook
- sound lands where the tempo map says, and changing a tempo leaves the notes alone
- added parts fit the chords in every genre, and damaged instrument files are refused without a crash
- every genre, instrument and voice preset produces clean, correctly levelled sound, and every export format is complete
