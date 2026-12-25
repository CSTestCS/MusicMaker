# What makes a song appealing, and how the app uses it

MusicMaker holds every song to a list of rules. Each rule comes from research on listeners or from statistics of real songs, and each can be measured. The composer uses the measurements to choose between its drafts, and the *Appeal check* on the Song frame tab shows the result for the song you are hearing.

The code is in [`src/compose/appeal.rs`](../src/compose/appeal.rs).

## What the research says

**Predictable, with some surprises.** Listeners prefer music between obvious and chaotic. Tunes of medium predictability are liked best ([Gold and others, 2019](https://www.jneurosci.org/content/39/47/9397)). In a study of 80,000 chords from 745 US Billboard songs, chords pleased most when listeners were sure what would come and were surprised, or were unsure and were not surprised ([Cheung and others, 2019](https://pure.mpg.de/pubman/faces/ViewItemFullPage.jsp?itemId=item_3175461_6)). Very popular songs have slightly more surprising chords than less popular ones, and more contrast between sections ([Miles and others, 2017](https://www.frontiersin.org/articles/10.3389/fnhum.2017.00263/full)).

**Repetition.** Adding repeats to pieces made listeners enjoy them more, even with difficult modern music ([Margulis, 2013](https://doi.org/10.2190/em.31.1.c)). Songs with more repetitive lyrics reached number one faster ([Nunes and others, 2015](https://myscp.onlinelibrary.wiley.com/doi/abs/10.1016/j.jcps.2014.12.004)).

**Singable tunes.** Music around the world shares small intervals, arched or falling phrases, few note lengths, short repeated phrases and a steady beat ([Savage and others, 2015](https://www.pnas.org/content/pnas/112/29/8987.full.pdf)). US hit melodies average about 2 semitones between notes ([Hamilton and Pearce, 2024](https://www.nature.com/articles/s41598-024-64571-x)). Tunes that get stuck in the head have common overall shapes with some unusual leaps ([Jakubowski and others, 2017](https://www.apa.org/pubs/journals/releases/aca-aca0000090.pdf)).

**A prominent, conventional, recurring hook.** These traits predict how fast people recognise a song ([Van Balen and others, 2015](https://archives.ismir.net/ismir2015/paper/000148.pdf)). Choruses are louder and slightly higher than other sections ([Van Balen and others, 2013](https://webspace.science.uu.nl/~veltk101/publications/art/ismir2013-chorus.pdf)).

**Medium syncopation.** Rhythms with a medium amount give the most pleasure and the strongest urge to move ([Witek and others, 2014](https://doi.org/10.1371/journal.pone.0094446); [Matthews and others, 2019](https://journals.plos.org/plosone/article?id=10.1371%2Fjournal.pone.0204539)).

**Build-up, release and new sounds.** Chills are linked to crescendos, new instruments, unexpected harmonies and section changes ([de Fleurian and Pearce, 2021](https://remidefleurian.com/files/2021-psycholbull.pdf)).

**An early start.** Introductions of US hits shrank from over 20 seconds in the 1980s to about 5 in the 2010s ([Léveillé Gauvin, 2018](https://news.osu.edu/has-music-streaming-killed-the-instrumental-intro)).

## The rules

"Real songs" are the 133 songs in 4/4 of the RS 200 rock corpus that have at least 60 melody notes. The last column is the share of them that keeps the rule. The limits are deliberately wide, because good songs break some of them.

| Rule | What is measured | Limit | Real songs |
| --- | --- | --- | --- |
| The tune moves in small steps | average interval; share of leaps of a fourth or more | 0.9–2.8 semitones; up to 18% | 93% |
| Surprise in the right amount | how unexpected each note is, given the last two | 1.6–2.75 bits | 95% |
| The tune can be sung | range without the highest and lowest 5% of notes | 4–18 semitones | 92% |
| The tune breathes | notes and beats between breaths | 3.5–12.5 notes, up to 7 beats | 94% |
| Phrases arch or fall | share of phrases with that shape | at least 65% | 78% |
| Phrases come home | share ending on a note of the home chord; share of the three main notes | at least 45%; at least 50% | 91% |
| The tune fits its chords | chord notes on the beat; long clashes | at least 50%; up to 10% | 73% |
| The tune repeats itself | how much of a typical bar was heard before | at least 55% | 71% |
| The rhythm repeats itself | the same, for rhythm only | at least 58% | 99% |
| The tune still develops | different bars among the first 32 | 20–97% | 94% |

| Rule | Limit |
| --- | --- |
| The tune starts soon | within 25 seconds, or 20% of a long piece |
| The hook comes early | within 85 seconds and 45% of the song. Half of 890 chart songs reach the chorus in 46 seconds, nine in ten in 85 |
| The hook comes back | at least twice in songs over 100 seconds |
| The hook stands out | more energy than the verse and not lower in pitch |
| The peak comes late | the strongest section ends after 60% of the song |
| New sounds arrive | at least one part enters after the start |
| Sections belong together | neighbours share at least half of their chords |
| The chords feel familiar | 1.5–4.3 bits of surprise per chord. Nine in ten chart songs have 1.9–3.9 |
| Surprising chords are rare | at most 20% above 6 bits |
| There is a home chord | at least 12% of the time |
| The groove has some syncopation | 0.25–4.5 per bar, averaged over kick, bass, chords and tune |
| The beat is steady | at least half of the beats are sounded |

Rules that make no sense for a piece are left out. A drifting relaxation piece has no hook, and a piece without drums has no groove.

## How the composer uses them

- **Tune.** Dozens of short ideas are drafted for every new section. Each note follows the last one with the likelihood it has in real songs, pulled towards a contour, the chords and the seed's personality. The best ideas are combined into four-phrase plans such as *a b a b* or *a a b a*, and the plan that measures best is kept. A finished tune that misses a rule is written again, up to six times.
- **Hook.** It comes back unchanged. Finales, breakdowns and middle sections may bring it back in another light.
- **Chords.** Each progression is the best of several drafts, judged by surprise and by how clearly it has a home. Some drafts are loops shared by many chart songs, and the card names how many.
- **Form.** Up to 24 forms are drafted, and the first with an early hook that returns and a late peak is kept.
- **Groove.** Bass and chord patterns are written again while they are too square or too busy.
- **Mix.** The lead sits clearly in front.

The seed still decides which of the many songs that keep the rules you get.

## How well it works

`tests/appeal.rs` composes 858 songs, three for every genre and function. Every song must keep at least 80% of the rules, and the average must be above 97%. The same test shuffles the notes and chords of some songs and requires the rules about the tune to notice.

What this cannot show is whether you will like a song. The rules describe what many listeners share, mostly in studies of Western pop. They are averages, not taste, and passing them does not make a hit.

## The data

`src/compose/hits.rs` holds small tables: how often each melodic step, rhythm, chord change and four-chord loop occurs. Only rhythms and loops shared by several songs are listed, so no song can be read back from them. They were counted from:

- the RS 200 corpus by Trevor de Clercq and David Temperley ([rockcorpus.midside.com](http://rockcorpus.midside.com)), CC BY 4.0
- the McGill Billboard annotations by John Ashley Burgoyne, Jonathan Wild and Ichiro Fujinaga ("An Expert Ground Truth Set for Audio Chord Recognition and Music Analysis", ISMIR 2011), CC0

The surprise limits were checked on songs left out of the count: tables made from half of the songs give the other half a median of 2.3 bits, against 2.2 for the songs they were made from.

`tools/build_hit_tables.py` rebuilds the tables. `tools/prepare_corpus.py` and `cargo run --example judge` repeat the check on real songs.
