# The measured ears

`ears.blood` holds how a head and its two ears change a sound that comes from 441 directions. It is made from the SADIE II database of the University of York, [York Research Database, 2018](https://www.york.ac.uk/sadie-project/database.html), from the file `D1_48K_24bit_256tap_FIR_SOFA.sofa`. Its head D1 is a Neumann KU 100, a head without a body, measured from 8,802 directions.

## License

The database is Copyright 2018, University of York, and licensed `SPDX-License-Identifier: Apache-2.0`. `ears.blood` is derived from it and carries the same licence. A copy of the licence goes to whoever receives the database or something made from it. [LICENSE.txt](LICENSE.txt) is that copy, below the credit to the university and a line on what was changed. The packager puts it as `SADIE-II-LICENSE.txt` into every game that says `.at`: into `Contents/Resources` of the app, beside the player on Linux and beside the page.

## What was changed

1. 441 of the 8,802 directions stay. They were added one after another, each time where the mix of the three nearest was furthest from the measurement. They lie closer where a head changes a sound most, and the widest gap is 12 degrees.
2. Each response became the shortest one with the same strength at every pitch, a minimum phase. Its delay was measured against the original and stands beside it, as one number for both ears.
3. The set was made 3.74 dB louder. On average over the 8,802 directions, 200 Hz to 16 kHz, a sound with a place is as loud as one without. They lie closer together in some places than in others, and with equal weight for every part of the sphere it is 0.4 dB louder.
4. The samples were rounded to steps as coarse as they may be for a line from 100 Hz to 16 kHz to stay within 0.08 dB of the measurement, and packed with a Rice code.

| Directions | As many as an even net of | Size | Time between the ears, off by | Level between the ears, off by | Level of one ear in a third of an octave, off by |
| --- | --- | --- | --- | --- | --- |
| 441 | 8 degrees | 206 kB | 1.2, 6.2 and 13.0 µs | 0.15, 0.59 and 1.53 dB | 7.0 dB, 102 degrees to the left and 25 up |
| 621 | 6 degrees | 290 kB | 0.9, 4.0 and 11.3 µs | 0.12, 0.43 and 1.00 dB | 5.3 dB, 92 degrees to the left and 15 up |
| 863 | 5 degrees | 402 kB | 0.6, 2.3 and 7.4 µs | 0.09, 0.31 and 0.83 dB | 3.5 dB, 100 degrees to the right and level |

The errors are those of the directions that were left out, in what the mixer writes, against their own measurement. The time is the peak of the cross-correlation of the two ears up to 1,500 Hz. Time and level between the ears have the middle, the value at 95 % and the worst. The last column has the worst direction alone, in the ear that is turned away. The limits set for the choice were 10 µs and 1 dB in the middle, and the smallest set is far inside them.
