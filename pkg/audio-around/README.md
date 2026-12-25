# The measured ears

`ears.blood` holds how a head and its two ears change a sound that comes from 441 directions. It is made from the SADIE II database of the University of York, [York Research Database, 2018](https://www.york.ac.uk/sadie-project/database.html), from the file `D1_48K_24bit_256tap_FIR_SOFA.sofa`. Its head D1 is a Neumann KU 100, a head without a body, measured from 8,802 directions.

## License

The database is Copyright 2018, University of York, and licensed `SPDX-License-Identifier: Apache-2.0`. `ears.blood` is derived from it and carries the same licence. A [copy of the licence](https://www.apache.org/licenses/LICENSE-2.0) goes to whoever receives the database or something made from it, so a game that says `.at` names it among its credits.

## What was changed

1. 441 of the 8,802 directions stay. They were added one after another, each time where the mix of the three nearest was furthest from the measurement. They lie closer where a head changes a sound most, and the widest gap is 12 degrees.
2. Each response became the shortest one with the same strength at every pitch, a minimum phase. Its delay was measured against the original and stands beside it, as one number for both ears.
3. The set was made 3.74 dB louder. On average over all directions, 200 Hz to 16 kHz, a sound with a place is as loud as one without.
4. The samples were rounded to steps as coarse as they may be for a line from 100 Hz to 16 kHz to stay within 0.08 dB of the measurement, and packed with a Rice code.

| Directions | As many as an even net of | Size | Time between the ears, off by, middle and 95 % | Level between the ears, off by, middle and 95 % |
| --- | --- | --- | --- | --- |
| 441 | 8 degrees | 206 kB | 1.2 and 6.2 µs | 0.12 and 0.56 dB |
| 621 | 6 degrees | 289 kB | 0.9 and 4.0 µs | 0.09 and 0.39 dB |
| 863 | 5 degrees | 401 kB | 0.6 and 2.3 µs | 0.06 and 0.25 dB |

The errors are those of the directions that were left out, against their own measurement. The limits set for the choice were 10 µs and 1 dB in the middle, and the smallest set is far inside them.
