# Sound

[aion.audio](../pkg/audio/sound.blood) plays, stops, fades and groups the sounds of a game, with one line each. A sound is a file or a run of tones. The same mixer runs on macOS, on Linux and in the browser, and it is written in Blood alone. The whole mix never gets louder than a ceiling that the game sets.

A game that does not list the package holds none of it. Its program links no sound library, its page has no button for sound, and [the window of the pause](Player.md#the-interface) shows no switch for it. The marble that [aion.game.plant](../pkg/game-plant/main.blood) makes grows by 167 kB in the browser when it lists the package, 66 kB of it on the way with gzip, and its Mac program grows by 165 kB.

## Play a sound

Put the file into the `files` of [aionios.json](Game.md#the-game-in-aioniosjson), beside the pictures. List `aion.audio` in the manifest of the game. Then keep an `aion.audio.Sound` in the presenter and hand on what it was told:

```blood
pub struct View {
    priv sound: aion.audio.Sound
}

impl aion.player.Presenter<Art, World, Hit, Keys> for View {
    fn committed(mut p: Self, tick: u64, state: World, events: [Hit]) {
        for _ in events { p.sound.play(aion.audio.file("bell.flac")) }
    }
    fn sounds(mut p: Self) -> Vec<aion.scene.Order> { p.sound.orders() }
}
```

`stage` does not see the files that end in `.wav` or `.flac`. The player opens them itself.

`play` takes a cue and returns the voice, which is how the game reaches that one sound later.

| Cue | Plays |
| --- | --- |
| `aion.audio.file("bell.flac")` | A file, by its last name |
| `aion.audio.tone(440.0, 660.0, 120)` | A tone that slides from 440 to 660 Hz in 120 ms and dies away |
| `aion.audio.tones([...])` | Several tones, each an `aion.scene.Tone` with its own start and strength |

| Word after a cue | Does |
| --- | --- |
| `.loud(0.4)` | Sets the volume, 0 to 8. 1 is the level of the file |
| `.pitched(1.2)` | Sets the pitch and the speed together, 0.125 to 8 |
| `.loops()` | Begins again without a gap at the end. Tones do not loop |
| `.on(aion.audio.MUSIC)` | Puts the sound into a group. Without the word it is in `EFFECTS` |
| `.at([x, y, z])` | Lets it come from [a place](#sound-at-a-place) in the world |

| Word of `Sound` | Does |
| --- | --- |
| `stop(what)` | Ends it within 11 ms, so that it does not click |
| `fade_out(what, seconds)` | Ends it slowly |
| `fade(what, volume, seconds)`, `volume(what, volume)` | Changes the volume, slowly or at once |
| `bend(what, pitch, seconds)`, `pitch(what, pitch)` | Changes the pitch, slowly or at once |
| `pause(what)`, `go_on(what)` | Holds it and lets it go on where it was |

`what` is a voice or a group. So music gives way to a voice in one line, and comes back in another:

```blood
p.sound.fade(aion.audio.MUSIC, 0.2, 0.5)
```

A sound that follows the play is a loop whose volume and pitch the game sets again in every tick, as the rolling [marble](../pkg/world-sample/sample.blood) does. Each change is spread over one block of 2.7 ms, so it does not crackle.

A word about a voice that has ended does nothing. A number that is not finite counts as silence for a volume and as 1 for a pitch. A volume or a pitch outside of its range takes the nearest value inside.

## Sound at a place

One word more gives a sound a place in the world, in the same lengths as the forms:

```blood
let bell = p.sound.play(aion.audio.file("bell.flac").at(tower))
```

It then comes from that side, above or below, and gets quieter with the distance. A sound that comes nearer sounds higher, and one that leaves sounds lower. A stereo file becomes one sound, its two sides mixed.

The ear is the camera of [the world](World.md), and follows it without a word from the game. A game without a world, or one that wants the ear elsewhere, such as at the head of its hero, says `hears` once or in every tick. From then on the ear is the game's until the scene ends.

| Word after `.at` | Does | Without it |
| --- | --- | --- |
| `.near(8.0)` | Keeps the full volume up to this distance in metres. From there on twice the distance halves it | 1 m |
| `.falls(fall)` | Chooses another law of distance, as an `aion.scene.Fall`: `Inverse`, `Linear` or `Exponential` | `Inverse` with `steep` 1 |
| `.wide(3.0)` | Gives it a size in metres, so a waterfall does not sit in one point | A point, which [closer than 2 m](#how-close-it-comes) is 10 cm wide |
| `.aimed(beam)` | Makes it loud on one side only, as a horn is. An `aion.audio.Beam` has a direction, two angles and the volume behind | Alike all round |

| Word of `Sound` | Does |
| --- | --- |
| `place(voice, to)` | Moves it. Said in each tick, the sound glides from one place to the next |
| `aim(voice, toward)` | Turns its beam |
| `hears(ear)` | Puts the ear at an `aion.audio.Ear`: a place, where it looks, what is up, and how long a metre is |
| `through(aion.scene.Through)` | Says what the player listens with. Without it the device says so, see [below](#headphones-and-speakers) |

`near` is the word to set first. A camera often stands ten metres from what it shows, and a sound with the usual 1 m is then 20 dB quieter than the same sound without a place.

A step of more than 343 metres a second is a jump, and the sound is then simply there. `doppler` in [the settings](#settings) says how strongly a movement bends the pitch. 0 turns it off.

### What it is built from

- **Ears.** The way a head and its ears change a sound was measured by the University of York for its [SADIE II](https://www.york.ac.uk/sadie-project/database.html) set, licensed under Apache 2.0. The engine holds 441 of the 8,802 directions of its head D1, a Neumann KU 100, closer together where a head changes a sound most. [Its notice](../pkg/audio-around/README.md) has the licence and the changes, and the packager puts the [licence and the credit to the university](../pkg/audio-around/LICENSE.txt) into every game that says `.at`, as `SADIE-II-LICENSE.txt`. Between the directions the engine mixes the three nearest. Three things of the measurement are kept: how strong each ear hears each pitch, how strong the two ears are against each other, and how much sooner one hears it. Each ear is the shortest filter with its measured strength, a minimum phase, and the time stands beside it and is mixed on its own. So two neighbours never cancel each other. The price is that the phase inside one ear is not the measured one.
- **Distance and beams.** The laws of the [Web Audio API](https://webaudio.github.io/web-audio-api/#Spatialization), `inverse`, `linear` and `exponential` and its two cones.
- **Speed.** The pitch is f (c − l) / (c − s), as in OpenAL 1.1, with c = 343.3 m/s, l for the speed of the ear and s for that of the sound along the line between them.
- **Speakers.** The panner of [ITU-R BS.2127-1](https://www.itu.int/rec/R-REC-BS.2127), section 6.1, for the layouts 0+2+0, 0+5+0, 0+7+0 and 4+7+0 of BS.2051.

A game that never says `.at` holds none of this, neither in its page nor in its program. The packager looks whether anything calls the word. In a game that does, the ears and their code add 263 kB to a page, 223 kB of it on the way with gzip, and 263 kB to a Mac program. A sound without a place has the same samples there to the last bit.

### Headphones and speakers

Two ears need two different mixes. With headphones each ear gets what it would hear. Through speakers the room and the listener's own head do that, so the sound goes to the speakers that stand around its direction.

| `Through` | Places are made for |
| --- | --- |
| `Device` | What the device says it is |
| `Headphones` | Headphones |
| `Stereo` | Two speakers, 30 degrees to each side |
| `Surround51` | Three in front, two at 110 degrees |
| `Surround71` | Three in front, two at 90 and two at 135 degrees |
| `Surround714` | The same and four above, 30 degrees up |

| | What it says | Without an answer |
| --- | --- | --- |
| macOS | Whether it is worn, stands in the room or is a screen's, and which speakers it has. The player asks again when another device takes over | Headphones |
| Linux | Nothing. ALSA's `default` device takes what the sound server is given, and names neither | Headphones. With a choice of speakers the player takes the widest layout up to it for which the device names each channel, and stereo when it names none |
| Browser | How many channels it takes. The Web Audio API names speakers only up to 5.1, so a page goes no further | Headphones with two channels, 5.1 with six or more |

`Report` in [aion.player.audio](../pkg/player-audio/speakers.blood) tells what the player uses, in `through`, and what the device said, in `worn`. When a game asks for speakers that are not there, the player prints it once and takes the nearest layout that is. A menu of a game can offer the choice, and hands it on with `through`.

PipeWire 1.6.12 names the channels of 5.1 and 7.1, but none of 7.1.4. So on Linux a game that asks for 7.1.4 plays through 7.1. The sound server mixes the channels down to the speakers of the output, also when another output takes over during play. The player does not learn which speakers that output has.

Sounds without a place, such as music, stay in the two speakers in front. The channel for the lowest tones stays silent, as BS.2127 has it for sounds with a place. The four speakers above 5.1 and 7.1 are missing, so there a sound from above comes from around.

### How close it comes

Each row was measured on what the mixer writes, against a text or a program that is not the engine's.

| What | Against | Result |
| --- | --- | --- |
| The 441 directions that the engine holds | The set as it was published | Level within 0.082 dB at every 47 Hz from 100 Hz to 16 kHz, and within 0.011 dB in thirds of an octave. Read finer, gaps that lie 75 dB under the loudest pitch differ by up to 4.5 dB. Above 18 kHz the engine is quieter, by 1 to 9 dB in the third of an octave at 20 kHz. What is not the sound stays 70.7 dB below it |
| 8,361 directions between them, time between the ears, as the peak of their cross-correlation up to 1,500 Hz | The same | 1.2 µs in the middle, 6.2 µs at 95 % and 13.0 µs at most, 48 degrees to the right and 18 down |
| The same, for the pitches in a third of an octave alone | The same | At 250 Hz 20 µs in the middle, 55 at 95 % and 88 at most, at 500 Hz 10, 27 and 44, at 1 kHz 6, 19 and 34 |
| The same, level between the ears | The same | 0.15 dB, 0.59 dB and 1.53 dB at most, 26 degrees to the right and 75 down |
| The same, level of one ear in a third of an octave | The same | At 1 kHz 0.1 dB in the middle and 0.8 at 95 %, at 5 kHz 0.2 and 1.0, at 16 kHz 0.4 and 2.1. At most 7.0 dB, at 16 kHz in the right ear with the sound 102 degrees to the left and 25 up |
| Distance from 2.5 m on and beams, 637 cases | The formula of the W3C | 0.0001 dB at most |
| The same, 636 cases | The panner of Chrome 159 | 0.0002 dB at most |
| Speed, up to 300 m/s | The formula of OpenAL | 0.01 cents at most with 60 or 120 ticks a second. With 144, where a tick is no whole number of samples, 0.04 cents up to 100 m/s and 0.5 at 300 m/s towards the ear, and there 0.9 with 90 |
| Speakers, 1,764 directions in each of the four layouts | The [reference program](https://github.com/ebu/ebu_adm_renderer) of the EBU for BS.2127 | The same gains to six digits, and all speakers at the same sample |
| Speakers on Linux, a noise that goes around the listener in 24 s, in stereo, 5.1 and 7.1 | The same rule, worked out beside it for the speakers in the table above | The share of each channel within 0.009, read from an output of PipeWire that leads nowhere |

A pure tone that comes towards the ear at 300 m/s wavers when a tick is no whole number of samples. What lies beside the tone is then only 4 dB under it with 90 ticks a second, 5 dB with 144 and 12 dB with 165. Up to 100 m/s it is at least 42 dB under it, and with 60 or 120 ticks at least 53 dB at every speed.

The largest errors sit in the ear that is turned away. The worst one is at a pitch that this ear hears 18 dB quieter than its loudest.

The engine holds 441 directions because twice as many would take twice the room in a page, and the time between the ears, taken over all pitches up to 1,500 Hz, is already closer than a listener tells in 95 of 100 directions.

| Directions | Size | Time between the ears, off by, middle, 95 % and most | Level between the ears, the same |
| --- | --- | --- | --- |
| **441**, as 8 degrees | 206 kB | 1.2, 6.2 and 13.0 µs | 0.15, 0.59 and 1.53 dB |
| 621, as 6 degrees | 290 kB | 0.9, 4.0 and 11.3 µs | 0.12, 0.43 and 1.00 dB |
| 863, as 5 degrees | 402 kB | 0.6, 2.3 and 7.4 µs | 0.09, 0.31 and 0.83 dB |

With practice a listener tells a step of [10 to 20 µs](https://open.lib.umn.edu/sensationandperception/chapter/interaural-time-difference-draft/), so for 95 of 100 directions the time between the ears as a whole is off by less than that. A single low tone can be off by more, because each ear is a minimum phase: around 500 Hz 15 of 100 directions are off by more than 20 µs, around 1 kHz 5 of 100. More directions do not cure that, for the 441 that the engine holds are off as much. All this holds for the head that was measured. Every other head has its own differences, and with a foreign one people [take front for back more often](https://ntrs.nasa.gov/citations/19930067961) than in a real room.

A point closer than 2 m counts as 10 cm wide, so that it does not leap about near the head. From there on its level leaves the formula, in 95 of 100 directions by at most 0.5 dB down to 1 m, 0.6 dB at 0.5 m, 1.1 dB at 0.2 m and 3.7 dB at 0.1 m. The step at 2 m itself is 0.2 dB in the middle and 1.1 dB at most. The ears were measured from 1.2 m, and nothing closer is known of them. A real sound right beside an ear is much louder in that ear than one from afar. Here the two ears come closer to each other instead, by 0.9 dB in the middle of all directions at 0.2 m and 6 dB at 0.1 m.

A point that moves straight through the head jumps from one side to the other. On eight lines through its middle or 3 cm beside it the loudest step in 5 cm is 2.4 dB, 0.9 dB with a size of 1 m and less than 0.1 dB with 3 m.

### What a place costs

The part of one core of an M4 Pro that the mix takes, over three runs of 20,000 blocks. The third run had some other work beside it. A block lasts 2.67 ms. Moving means a new place in every block, 375 times a second, which is more than a game asks for.

| Sounds | Playing | Heard | Part of one core | 999 of 1,000 blocks within |
| --- | --- | --- | --- | --- |
| Without a place | 64 | 64 | 0.21 to 0.22 % | 0.02 ms |
| One, on headphones | 1 | 1 | 0.10 % | 0.01 ms |
| On headphones, standing | 64 | 64 | 1.06 to 1.14 % | 0.16 ms |
| On headphones, all moving | 64 | 64 | 3.81 to 4.03 % | 0.35 ms |
| Through 7.1.4, all moving | 64 | 64 | 2.26 to 2.39 % | 0.28 ms |
| On headphones, all moving | 256 | 242 | 12.79 to 13.10 % | 0.75 ms |
| Through 7.1.4, all moving | 256 | 242 | 6.20 to 6.45 % | 0.59 ms |

A sound that stands still keeps its filters. One that moves gets new ones and fades over to them, so it costs about three and a half times as much on headphones. The mix takes no memory for either.

The same on a Ryzen 9 7950X with Linux 7.3, alone on the machine, over five runs, with the roll of the world sample as the sound:

| Sounds | Playing | Heard | Part of one core | 999 of 1,000 blocks within |
| --- | --- | --- | --- | --- |
| Without a place | 64 | 64 | 0.16 to 0.17 % | 0.01 ms |
| One, on headphones | 1 | 1 | 0.08 % | 0.01 ms |
| On headphones, standing | 64 | 64 | 0.92 to 0.93 % | 0.05 ms |
| On headphones, all moving | 64 | 64 | 3.38 to 3.42 % | 0.15 ms |
| Through 7.1.4, all moving | 64 | 64 | 2.19 to 2.20 % | 0.10 ms |
| On headphones, all moving | 256 | 190 | 10.07 to 10.13 % | 0.44 ms |
| Through 7.1.4, all moving | 256 | 190 | 5.89 to 6.57 % | 0.39 ms |

## Sound in a room

A place does not yet know walls. They follow with one word more, and it is the only one a game needs:

```blood
p.sound.play(aion.audio.file("bell.flac").at(tower).traced())
```

The walls are the forms that the game draws, where they stand at that tick. So a door that shuts takes the sound away, and a hall rings longer than a cellar.

The word itself is not in the engine yet, and no player traces a sound. What stands is [aion.audio.traced](../pkg/audio-traced/scout.blood), everything between a list of forms and the samples, and a program that holds each part against a formula that is known.

| Way of the sound | How it is found | What it does to the sound |
| --- | --- | --- |
| Straight | One ray between ear and sound | Nothing but distance and air |
| Through a wall | The same line, wall after wall | Low tones pass, high ones stay. A heavier wall lets less through |
| Around an edge | The shortest way over an edge where two faces meet outward, or over a free rim | High tones are lost first. The sound comes from the edge |
| Back from walls | Rays from the ear, up to three walls. Each way is then made exact as a mirror picture of the sound | Later, from the side of the wall, without what the walls took |
| Ringing | Rays from the ear that carry energy until nothing is left | One tail for all sounds together, with its own time for each of six octaves |

Each way has a time, a direction and a level in six octaves, from 125 Hz to 4 kHz. Sixteen ways beside the straight one are played for a sound, the loudest first, for 32 sounds at once. The others play as at [a place](#sound-at-a-place). A way is asked anew ten times a second at fixed ticks and fades over to the next answer in 85 ms. The same ticks give the same answers to the last bit, on a slow and on a fast machine.

Every form counts, also one that moves as a door does. Bodies with bones, grass and leaves with holes do not.

### What a wall is made of

A form that says nothing is `Plain`: three parts plaster and one part cloth, as a furnished room is. By Eyring's formula a room of 5 × 2.7 × 4 m then rings 0.4 to 0.8 s and a hall of 20 × 8 × 30 m 1.5 to 3.0 s. A cave of it sounds too dry and wants `Stone`.

| Material | Swallows at 125, 250, 500 Hz, 1, 2 and 4 kHz | Weighs, kg/m² | As |
| --- | --- | --- | --- |
| `Plain` | 0.12, 0.15, 0.17, 0.23, 0.21, 0.17 | 88 | A furnished room |
| `Plaster` | 0.14, 0.10, 0.06, 0.05, 0.04, 0.03 | 88 | A light inner wall |
| `Wood` | 0.15, 0.11, 0.10, 0.07, 0.06, 0.07 | 24 | Boards of 40 mm |
| `Stone` | 0.02, 0.02, 0.03, 0.04, 0.05, 0.05 | 460 | A wall of 20 cm |
| `Glass` | 0.18, 0.06, 0.04, 0.03, 0.02, 0.02 | 17 | A pane of 6 mm |
| `Metal` | 0.01, 0.01, 0.02, 0.02, 0.03, 0.03 | 16 | A sheet of 2 mm |
| `Cloth` | 0.07, 0.31, 0.49, 0.75, 0.70, 0.60 | 0.95 | A heavy curtain |
| `Earth` | 0.15, 0.35, 0.40, 0.50, 0.55, 0.80 | 780 | Half a metre of soil |
| `Water` | 0.01, 0.01, 0.01, 0.01, 0.02, 0.02 | 1000 | A pool |

What a material swallows is a row of the table of the PTB, `abstab_wf`, rounded to hundredths. The weights of plaster and glass were measured by the National Bureau of Standards (BMS 144, 1955), that of cloth stands in its row, and the others are a usual thickness times a density. How much a surface scatters is a judgement, because no table has it for all of them.

The engine does not guess the material from the look. Roughness and colour are about light and say nothing about waves of a metre, and what shines like metal may be gilded plaster.

### How close a room comes

`aion.audio_measure traced WORD` prints each of these.

| What | Against | Result |
| --- | --- | --- |
| Echoes of up to three walls in a box of 7.1 × 3.3 × 5.2 m, 200 places of ear and sound | The mirror pictures of Allen and Berkley, J. Acoust. Soc. Am. 65 (4), 1979, 62 for each place | With 2,048 rays 12,399 of 12,400 found and none false. The missed one is 24 dB under the sound at 1 m. Time within 0.002 samples, level within 0.00002 dB |
| The same box leaning, 228 m from the middle of the world, built of tiles of 0.3 m | The same | 12,397 found and none false. Time within 0.1 samples, level within 0.0004 dB |
| The leaning box with the sound on the floor right under the ear | The same | 12,074 found, one false. The missed ones are 15 dB under the sound at 1 m or quieter |
| The same in an L with a screen and a window, three places | A list made by trying every row of walls | With 2,048 rays all 60, none false |
| What one wall takes away, 10, 100 and 400 kg/m², straight and at 60 degrees | The mass law | 0.0 dB off |
| Sheets, slabs, houses, a sound inside a solid, 30 cases | The same, by hand | 0.0 dB off |
| A real brick wall of 591 kg/m² | Report BMS 144 of the National Bureau of Standards, 1955, panel 307 | The law lets 10 to 24 dB less through than the wall did. Real walls bend and leak |
| Around the rim of a thin wall, 0.5 to 130 degrees into the shadow | The exact answer for a half plane, the integral of MacDonald. The formula in use is that of Kouyoumjian and Pathak, NASA CR-2401, 1974 | Within 0.009 dB |
| Around a corner of 90 degrees, 0.5 to 69 degrees into the shadow | The exact answer for a wedge, as an integral and as a series | Within 0.024 dB |
| Over a rim at 1 kHz, Fresnel number 0.1, 1 and 10 | Maekawa, 10 log(3 + 20 N), an average of measured barriers | 2.3, 1.7 and 0.5 dB quieter than that |
| Over a wall of 0.3 and of 6 m, two edges | A sum of boundary elements, 125 Hz to 1 kHz | The thick one within 0.5 dB, the thin one up to 1.8 dB too loud |
| The time a room rings, a living room and a hall, walls that scatter fully | Eyring, J. Acoust. Soc. Am. 1, 1930 | The hall within 1.4 %. The living room 2.1 to 6.5 % longer. Eyring takes all ways between walls as equally long. With the correction of Kuttruff, Room Acoustics, as the help of Strutt and Prawda et al. 2020 give it, both rooms agree within 0.4 % |
| A living room with a soft ceiling and hard walls | Sabine and Eyring | Both formulas fail there, Eyring by up to 12 % with full scatter and by 42 to 178 % with a tenth of it. They assume that sound meets every wall alike. A second program of rays, written apart, agrees within 2.7 % |
| What the air takes, six octaves | ISO 9613-1, table as the Wikibook Outdoor Sound Propagation prints it | Within 0.2 % |
| The tail as samples, three rooms of 0.4 to 6 s | The seconds and the level asked, read back after Schroeder, J. Acoust. Soc. Am. 37, 1965 | Seconds within 3.2 %, level within 0.88 dB, the two ears unlike each other to 0.12 |
| A room that rings much shorter in the middle octaves | The same | Seconds up to 7.7 % and level up to 1.29 dB off. 5 % and 1 dB are the limits |
| A minute of full noise at 20 s and the loudest setting, also with a wild change each 2 s | It may not grow | It does not. 29.8 dB louder where 30 were asked |
| A click in a room of 7.1 × 3.3 × 5.2 m of `Plain`, played by the mixer on headphones | Eyring, J. Acoust. Soc. Am. 1, 1930, read from the samples between −5 and −35 dB after Schroeder, J. Acoust. Soc. Am. 37, 1965 | The ringing is 1.4 to 5.2 % longer in the six octaves. 5 % is what an ear can tell |
| The loudness of its tail | 16 π / A, with A for what the walls take | 1 to 4 dB quieter, beside a sound that comes from the side of one ear |
| Echoes from 45 directions, each octave | The same sound at that place | Within 0.1 dB on the mean of each octave. One direction alone up to 1.9 dB off from 125 Hz to 1 kHz, 3.4 dB at 2 kHz and 5.3 dB at 4 kHz |
| A way without a wall, against a sound at a place | The mix without the word | The same samples to the last bit |
| Eight answers of a worker | The same questions answered in line | The same to the last bit |

### What a room costs

A place is asked ten times a second. A worker can find the answers beside the game, with the same bits. One answer on an M4 Pro, alone in its turn, the middle of 15 in each of two runs:

| Sounds | A room of 6 forms | A town of 2,401 forms |
| --- | --- | --- |
| None, only how the place rings | 4.0 to 4.2 ms | 2.3 ms |
| 1 | 4.0 to 4.2 ms | 2.7 ms |
| 8 | 5.0 ms | 6.9 ms |
| 32 | 7.8 to 8.0 ms | 24.4 to 24.9 ms |

The slowest single answer took 10.4 ms in the room and 26.1 ms in the town. So 32 sounds in the town keep about a quarter of one core busy. The trees of the town were built in 2.5 ms, once.

In the mixer each traced sound here has 17 ways and all share one tail. The part of one core, and the time in which 999 of 1,000 blocks of 2.67 ms were done:

| Sounds | At a place | Traced | Blocks at a place | Blocks traced |
| --- | --- | --- | --- | --- |
| 1 | 0.13 % | 1.0 % | 0.02 ms | 0.08 ms |
| 8 | 0.24 % | 2.1 to 2.2 % | 0.02 ms | 0.16 ms |
| 32 | 0.63 to 0.64 % | 6.0 % | 0.05 ms | 0.40 ms |

One of the 48,000 traced blocks took 2.5 ms, the others 0.8 ms at most. The mixer holds 4.6 MB with rooms and 3.6 MB with places alone. `aion.audio_measure traced price` prints all of this.

### What a room does not do yet

- A wall is a sheet without stiffness. Real ones have a dip where they swing along, and gaps that leak.
- A sound that stands inside its own form is heard through that form.
- A wall made of two forms, one behind the other, counts twice.
- A beam shapes the straight way alone. The echoes of a horn come back as if it sounded to all sides.
- Echoes arrive from 12 directions around the head, mixed between the three nearest. The straight way keeps the exact one.
- The tail is one for all sounds, that of the room where the ear is. A sound in the next room rings with it too, as much of it as gets through.
- At the border of the shadow the sound drops by up to 6 dB at one step, spread over the 85 ms of the fade. In truth it begins to drop a little before.
- Of several edges only the loudest counts. Near the corner of a free sheet that is up to 7 dB too quiet. Past the end of an edge its neighbour is taken as loud as itself, a rule of this engine and not of a paper.
- Edges are hard, whatever they are made of.

### Texts that are sold

Three texts behind this page are sold, and the engine stands on what is free to read of them:

| Text | Edition | What was read | What was not |
| --- | --- | --- | --- |
| ISO 3382-1, how a room rings | First edition, 2009-06-15 | The first 6 pages, clauses 1 to 5.2.1, in the publisher's preview. The steps an ear can tell apart come from [table 1 of a paper by Odeon](https://odeon.dk/pdf/ISRA2013_Paper_The_ISO_3382_parameters_Can_we_simulate_them_Can_we_measure_them.pdf), ISRA 2013, which names the standard as its source | Annex A, which has those steps itself |
| ISO 9613-1, what air takes away | 1993 | What it covers, in its summary: 50 Hz to 10 kHz, −20 to 50 °C | The formula and its tables |
| AES17, how a change of rate or pitch is measured | 2020 | The title page and the list of contents, and descriptions of the edition of 1998 by others | Every clause |

So no result of the engine claims to follow one of the three.

## Groups

`MUSIC`, `EFFECTS`, `VOICES` and `MENU` have names. `aion.audio.group(0)` to `aion.audio.group(11)` are the game's own. The volume and the pitch of a group multiply those of its sounds.

A paused game holds every group but `MENU`. `p.sound.rests(aion.audio.MUSIC, false)` lets music play on during a pause. A hidden window or page holds all of them. When a scene ends or starts again its sounds stop, and the groups go back to their start.

## Settings

`aion.audio.Settings` holds the values that a maker turns by hand. It derives [aion.tune](Tune.md), so an editor or a slider lists them with their ranges and changes them while the game runs. `p.sound.tune(settings)` hands them on, and costs nothing while they stay the same.

| Setting | Means | Range | Start |
| --- | --- | --- | --- |
| `heard` | How many sounds are heard at once | 1 to 256 | 64 |
| `ceiling` | The highest peak of the whole mix | −20 to −1 dBTP | −1 dBTP |
| `release` | How long the mix takes to get loud again after a peak | 0.05 to 2 s | 0.2 s |
| `doppler` | How strongly a movement bends the pitch, 1 as in the air | 0 to 4 | 1 |

The volume of a group belongs in a struct of the game that derives `aion.tune.Tune`. The game then calls `p.sound.volume(aion.audio.MUSIC, feel.music)` when the value changes.

## Files

| Kind | Holds |
| --- | --- |
| WAV | 8, 16, 24 and 32 bit whole numbers, 32 and 64 bit floats from −1,000 to 1,000 |
| FLAC | Every way of packing in [RFC 9639](https://www.rfc-editor.org/rfc/rfc9639), 4 to 32 bits. Rate, channels and bits stay the same within a file |

A sound has one or two channels and a rate from 8,000 to 192,000 Hz. The mixer runs at 48,000 Hz and brings every other rate to it. A file of 48,000 Hz played at pitch 1 is not touched at all.

A file of up to 262,144 samples, which is 2.7 s in stereo and 5.5 s in mono, is read whole when the game opens. A longer one is read from the disk while it plays, and holds 512 KiB for each channel and each time it plays. The player reads 2.7 s ahead with each picture, so a picture that takes longer than that leaves a gap. In a browser the page fetches the files when the player turns the sound on.

A file that cannot be read is silent. The player prints its name and the reason once and goes on.

`Decoder` in [reader.blood](../pkg/audio/reader.blood) is what a kind of file has to do. `shape` tells the rate, the channels, the bits and the length. `next` adds the next packet to two lists of samples, one for each side. `seek` goes to a frame or to the last packet that begins before it, and returns where it is. A kind gets the file as one slice of bytes, holds no memory of the file and fails with `Unreadable` and a reason. `Reader` lists the kinds and tells them apart by their first bytes.

## Many sounds

A game may play 1,000 sounds at once. At most `heard` of them are mixed, the loudest first. Loud means the volume of the sound and its group times the loudest sample in the piece of the file that plays, so a quiet part of a loud file gives its place away. A sound that is heard keeps its place until another one is 1.5 dB louder, so two alike do not take turns.

A sound that is not heard keeps its time. When its turn comes it goes on where it would be by then, and fades in over one block of 2.7 ms. There is room for 1,024 sounds. One more takes the place of the quietest.

The part of one core of an M4 Pro that the mix takes, over three runs with nothing else running:

| Playing | Heard | At pitch 1 | At other pitches |
| --- | --- | --- | --- |
| 1 | 1 | 0.06 % | 0.08 % |
| 64 | 64 | 0.21 to 0.22 % | 1.66 to 1.72 % |
| 1,000 | 64 | 0.64 to 0.66 % | 2.12 to 2.22 % |
| 1,000 | 1 | | 0.56 % |
| 1,000 | 256 | | 6.88 to 7.03 % |

One more stereo file that is read while it plays takes 0.03 to 0.17 %, its unpacking included. The slowest of the 60,000 blocks with 1,000 sounds and 64 heard took 0.34 ms of the 2.67 ms that a block lasts. The mix takes no memory while it runs.

## The mix never clips

A limiter stands at the end of the mix. It looks 1.5 ms ahead and turns the whole mix down before a peak arrives. Peaks count as the device will draw them between the samples, which is what dBTP means, by the four filters in annex 2 of [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770). While nothing reaches the ceiling the samples pass unchanged to the last bit.

It cannot let a peak through, whatever the game plays. A number that is none would pass every comparison, so a file that holds one is refused when it is read, and so is one with a sample beyond 1,000 times full scale. That much at the highest volume in all 1,024 places is still far from the largest number the mixer can hold. For numbers this is why.

1. The mix is cut into parts of S = 32 samples. For each part the limiter knows P, the highest value that any of the four filters gives in it, and X, the highest sample that those filters read.
2. The gain is a straight line inside each part and bends only between two parts. A part asks for a gain of at most `c / (P + 0.081 X)`, where c is the ceiling. The gain at each bend is at most what each part asks that a filter can read around it.
3. A filter reads 12 samples. With a gain that changes along the way, its result is at most the gain in the middle times P, and an error. The error is at most the slope of the gain times X times the sum of each weight of the filter times its distance from the middle. That sum is 2.58 at most, and the slope is at most the gain divided by S, so the error is at most 2.58 / 32 = 0.081 times the gain times X.
4. Both together are the gain times `P + 0.081 X`, which is at most c.

The price is that it turns down up to 0.65 dB sooner than it has to. Between the points that the four filters see a peak can still be a little higher. Six signals from 12 to 42 dB over full scale came out with peaks from −1.68 to −1.19 dBTP when drawn 32 times finer, with the ceiling at −1. FFmpeg draws them with another filter and reads −0.6 dBTP for noise that is full up to 24 kHz, and −1.3 or less for the others.

## Loudness

`aion.audio_measure loudness FILE...` tells how loud files are, by BS.1770-5 and [EBU R 128](https://tech.ebu.ch/publications/r128): the whole, the range, the loudest moment, the loudest three seconds and the true peak. A game has no loudness of its own that a rule asks for. The numbers help to bring files to one level before they go into a game.

The signals of EBU Tech 3341 and 3342 that can be made from their description read within 0.05 LU of what they should, and the ranges to 0.1 LU. The `ebur128` filter of FFmpeg gives the same numbers to 0.1. The programmes that the EBU offers as recordings are not among them, except for one.

## The same samples everywhere

The mix calls no function of the system and fuses no operation, so the same orders give the same samples to the last bit. `aion.audio_measure same` plays 80 sounds and prints a hash of 256,000 samples:

| | On every system |
| --- | --- |
| `same flat`, `same silent` | 8989795430168968841 |
| `same placed` | 15562369237841750382 |
| `same speakers` | 17086910919371318099 |

The order that a scene's tick gives begins with the next block that the device asks for, so what the player hears live also depends on when that was. A [movie](Capture.md) begins each order in the block of its tick, and gives the same track each time.

## From the press to the sound

The time has four parts, and the first one belongs to the game:

| Part | At most, with 60 ticks a second | At most, with 120 |
| --- | --- | --- |
| The press waits for the end of its tick | 16.7 ms | 8.3 ms |
| The device wakes the player with its next block | 2.7 ms | 2.7 ms |
| The device takes the sound with the block after that | 2.7 ms | 2.7 ms |
| The limiter looks ahead | 1.5 ms | 1.5 ms |
| Together | 23.6 ms | 15.2 ms |

A game with more ticks a second gets the first part down.

The second part stands in place of the wait for the next picture, which is up to 16.7 ms on a display of 60 Hz. The device wakes the player at each block only while a press waits for its tick, so play without a press costs nothing more.

The real play loop on the real device of an M4 Pro, muted and with nothing else to do, with 135 presses at 60 pictures a second:

| | 60 ticks a second | 120 ticks a second |
| --- | --- | --- |
| From the press to the end of its tick, most | 18.8 ms | 13.3 ms |
| From the press to the device, middle | 15.8 ms | 10.2 ms |
| From the press to the device, 95 % | 21.6 ms | 14.0 ms |
| From the press to the device, most | 23.3 ms | 16.0 ms |
| With the delay that the device reports, most | 28.2 ms | 20.9 ms |

A machine with too much to do takes longer. Ten minutes at 60 ticks a second, beside whole compiler runs that wanted more than twice the 12 cores, gave 224,970 blocks and none was missed. Of 1,655 presses 95 % reached the device within 24.7 ms. The slowest took at least 25.8 ms and at most 71.9 ms. The measuring program loses its core there too, so it can only name two bounds. The end of the tick itself came up to 23.0 ms after the press, because the player got its turn late.

The same loop on a Ryzen 9 7950X with Linux 7.3 and PipeWire 1.6.12, muted, with 64 loops, 4 blocks held and an output that leads nowhere. Quiet means three minutes in which only eight such players ran, and builds means ten minutes in which eleven of them ran beside whole compiler runs from an empty store:

| | 60 ticks, quiet | 60 ticks, builds | 120 ticks, quiet | 120 ticks, builds |
| --- | --- | --- | --- | --- |
| Blocks | 67,481 | 224,989 | 67,478 | 224,992 |
| Blocks missed | 0 | 0 | 0 | 0 |
| Presses | 177 | 596 | 179 | 591 |
| From the press to the device, middle | 13.2 ms | 13.9 ms | 10.0 ms | 10.1 ms |
| From the press to the device, 95 % | 21.1 ms | 21.3 ms | 13.9 ms | 13.8 ms |
| From the press to the device, most | 23.4 ms | 25.5 ms | 14.7 ms | 19.9 ms |

The bar is 25 ms at 60 ticks a second, and it stands for a machine that is not overloaded. Beside builds the thread that runs the game waits for a core like every other, and no code for sound cures that. At 60 ticks 1 or 2 of about 600 presses came later than 25 ms there, and up to 6 in another ten minutes with twice as much of the machine busy. What the sound can do there is miss no block, and that is what [the turn of its thread](#the-device) is for.

Places change none of this. Eight players on that machine, each with 64 loops that go around the listener, on headphones, in stereo, 5.1 and 7.1, played 299,922 blocks in 100 quiet seconds and missed none. Beside twelve whole compiler runs at once, which wanted more than five times the 32 threads, players whose loops had a place missed 15 of 741,811 blocks and players whose loops had none missed 16 of 741,987. Beside four compiler runs, with three quarters of the machine busy, neither missed one. When the player changes to other speakers the sound is silent for 3 to 88 ms.

The press counts from the moment when the engine receives it. A keyboard, wireless headphones and the air add their own time.

## The device

- **macOS.** The mix runs inside the call in which Core Audio asks for samples. A thread of the engine's own beside that call was no better and one more thing to go wrong. The call asks for no memory and takes no lock. The player asks for blocks of 128 frames, which is 2.7 ms.
- **Linux.** A thread mixes one block after another and hands it to ALSA's `default` device, which lets it wait until there is room. The device holds 4 blocks, 10.7 ms. When it runs dry it is prepared again at once, and the player counts it. The player and the thread count for each other with the semaphores of the C library: one counts the orders that are ready, one the places that are free. With more than two channels the player asks the device which speaker each channel belongs to and mixes in that order, because PipeWire has its own order and takes no other. The thread never waits for the player, only for the device. Building a player with sound needs ALSA's development files, `libasound2-dev` on Debian.
- **Browser.** The mix runs in an [AudioWorklet](https://webaudio.github.io/web-audio-api/#AudioWorklet), on the browser's thread for sound. The page starts a second copy of the game's own module there and sends it the orders. So a slow picture does not disturb the sound. A page needs `https` or `localhost` for it. Without an AudioWorklet the page's button is off and says so, and the game plays on.

The thread on Linux has to get a core every 2.7 ms. It asks the system for a turn before others in this order, and `turn` in `aion.player.audio.Report` says which one it got. The player prints it when blocks were missed.

| `turn` | The thread has | The system grants it |
| --- | --- | --- |
| `.RealTime` | `SCHED_FIFO` at level 1, the lowest real-time priority. It goes before every ordinary program | When the user's limit `RLIMIT_RTPRIO` is above 0. The kernel starts it at 0, and a distribution or the administrator raises it. `ulimit -r` prints it |
| `.Short` | A slice of 0.1 ms, which brings its turn sooner | To [every thread](https://github.com/torvalds/linux/blob/v6.12/kernel/sched/syscalls.c) since Linux 6.12 |
| `.Ordinary` | What every thread has | Always |

Core Audio and the browser call the mix themselves, so there `turn` is `.Asked`. The engine does not ask [RealtimeKit](https://github.com/heftig/rtkit), a service that gives a real-time priority over D-Bus.

The same ten minutes beside builds, each way with 224,835 to 224,994 blocks. `.Ordinary` stands for a thread that asks for nothing:

| | Missed with 4 blocks held | With 2 |
| --- | --- | --- |
| `.RealTime`, 60 ticks | 0 | 0 |
| `.RealTime`, 120 ticks | 0 | 1 |
| `.Short`, 60 ticks | 0 | 0 |
| `.Ordinary`, 60 ticks | 8 | 92 |

In the busier ten minutes, where another program gave the thread its turn, 60 ticks missed 0 and 1 with `.RealTime`, 5 and 45 with `.Short`, and 16 and 134 with `.Ordinary`.

A thread in real time must not hold a core. It mixes one block and then waits until the device has room for the next. A device that takes 1,024 blocks without a single wait keeps no time, as ALSA's `null` does. The thread ends then, the player prints the reason, and play goes on without sound.

When play ends the player drops what the device still holds. So it also ends at once when the sound server stands still or its output is gone.

## Nobody listens yet

Without a working device the player prints the reason and goes on without sound. A device can also start later than the scene, stop on the way, or be open and never ask for a block, as behind a locked screen. A page has no sound until its player turns it on. One rule in [pending.blood](../pkg/player-audio/pending.blood) serves all of them.

The player keeps a picture of what should sound: for each sound its place in the file, its volume, its pitch and its fades, and the last three for each group. An order changes the picture and is then forgotten, so an hour without a listener takes no more memory and no more time than a minute. When the device makes its first block it gets the whole picture. Music goes on where it would be by then, a fade is as far as it would be, and a short sound that is over does not come. The picture holds 1,024 sounds, and of those that do not loop the last eight of each file.

A device that makes no block for half a second of game time counts as gone. When it comes back the mixer first forgets what it played and then gets the whole picture. In a shorter gap the orders wait. A sound that is up to 0.1 s late then plays from its beginning, and one that is later joins in where it would be.

On Linux the sound server can die while a game plays. ALSA gives no notice of its return, but the write that fails is notice of its death. The player prints one line, closes the device and opens it again at once, on a thread of its own, so the game never waits. systemd holds PipeWire's socket while PipeWire is down, so the request stays there until a server takes it. A new server has no output in its first moments, and WirePlumber then turns a stream away. So the player sets `node.linger` for each stream after its first through the variable `PIPEWIRE_ALSA`, unless the user has set that variable. The stream stays, and `snd_pcm_hw_params` returns when it has an output. No clock runs, and while all is well the player only compares one number for each picture. A change between stereo, 5.1 and 7.1 during play takes the same thread. It too waits for an output when there is none, and in 2 of 12 changes the sound was away for one picture more.

With PipeWire 1.6.12, WirePlumber 0.5.19 and a server that starts at once the sound was back 0.05 s after the old one was killed. When the output came a second after the server, the sound was there 0.03 s after the output. A circle through 7.1 went on at the angle where it would have been. The game's own thread spent less than 1 ms on it. While no server returns the game plays on in silence, and it still ends at once. Without a held socket, as when the server was started by hand, the device does not open, and the player prints that and goes on without sound. It does the same when the new server dies before it took five blocks.

An hour at 120 ticks a second without a listener, in which a rolling marble sets the volume and the pitch of its loop in every tick, left no order waiting and no file open. On an M4 Pro a tick's orders took 90 ns on average and 26 µs at most, and the process stayed at 8 MB. Music was one block of 2.7 ms from its place when the device started. A loop whose pitch never stops changing was 0.85 s from its place after 50 minutes.

When play ends the player prints how many blocks were missed, if there were any. A block is missed when the device had to play without it.

## Measure it yourself

[aion.audio_measure](../pkg/audio_measure/main.blood) needs no device:

| Command | Tells |
| --- | --- |
| `flac FILE...` | Whether each file gives the samples whose digest it carries |
| `loudness FILE...` | How loud each file is |
| `render SCORE.json OUT.wav BLOCKS FILE...` | Writes what the mixer makes of a list of orders |
| `crowd SOUNDS HEARD straight FILE...` | What so many sounds cost. `bent` in place of `straight` plays them at other pitches, `placed` at places, `moving` at places that change, and `speakers` the same through 7.1.4 |
| `traced box` | How close echoes, ringing, walls and corners come to what is known. `ring`, `wall`, `corner` and `late` in its place print the others, `heard` and `panned` how an echo sounds beside a sound at its place |
| `traced room OUT.wav` | A click in a room, as the mixer plays it |
| `same flat` | The hash that has to be the same on every system. `silent` plays the same with the ears there and no place given, `placed` with places on headphones and `speakers` through 7.1.4 |

[aion.audio_device](../pkg/audio_device/main.blood) plays files in loops through the real play loop and the real device, always muted. It reads presses and pictures from its input, so another program sets the beat. It prints how many blocks were missed, which turn the thread got and how long a press took. It looks for the moment when the device takes the sound, so it prints two times, its last look before and its first look after. They are the same on a quiet computer and lie apart on a busy one, where the program does not always get a core to look with. Each look ends with the next beat, so the program also ends when the device stands still. It then prints how many presses never reached the device.

```sh
blood build --release aion.audio_device.main -o target/audio_device
beats | target/audio_device 60 64 4 device music.flac
```

`beats` stands for any program that writes one byte for each picture, and the letter `k` for a press. `60` is the rate of the ticks, `64` how many times the file plays at once, `4` how many blocks a Linux device holds ready, and `device` what the sounds are made for. With `headphones`, `stereo`, `5.1`, `7.1` or `7.1.4` in its place the sounds move around the listener, and the program prints which of them the device took.
