# Soak runs: what was measured

`tools/soak-check.sh` plays songs back to back in an invisible session with a silent output. The stand-in singer is the
song's own sound: the silent output is also the microphone. What is late in the player is therefore late in the "voice" too.

Run it at normal priority: `HEAVY_NO_LOCK=1 HEAVY_MEM=4G HEAVY_NORMAL_PRIORITY=1 tools/heavy.sh …`. At `heavy.sh`'s low
priority the player does not get the processor in time when the machine is busy, and the run counts drop-outs that the app
started by hand would most likely not have.

## Runs of 2026-12-17

| | Three hours (bf1d09a) | 20 minutes (ea5343d), quiet | 20 minutes, beside a build | 20 minutes, after the build |
|---|---|---|---|---|
| Processor weight | 20 (low) | 100 (normal) | 100 | 100 |
| Load | 2.4 to 2.7, in the bad hour 4.7 | 3.9 | 28, highest 33 | 14, highest 30 |
| Player's underruns | **21, all within one hour** | 0 | 0 | 0 |
| Gaps counted by PipeWire | 0 | 0 | 0 | 0 |
| Worst clock slip over 15 s | −107 ms | 0 ms | −4 ms | −8 ms |
| Whole songs with full points | 29 of 35, the six others in the bad hour | 1 of 1 | 1 of 1 | 2 of 2 |

**The 21 underruns are not read as a fault of the app.** They came at a load of only 4.7 with the low processor weight; at
the normal weight there were none at a load of 28. This is the likely explanation, not a proof: the busy part of the second
run was under four minutes of building and some minutes of other programs' work. The player's buffer stays at mpv's 0.2 s.

## One song that lost 3.8 % of its points

In the 20-minute run "From YouTube" with a skip got 86,700 of 90,100 points at a load of 26 to 30, without an underrun.
**The cause is not known.** The same song was sung six times more with a trace (a build of its own, not in the repository)
of what the output played, what the microphone delivered, every analysis, and the clock:

| | Quiet, 2 songs | Busy, 4 songs (load up to 8 in two, up to 34 in two) |
|---|---|---|
| Points | all | all |
| Longest time between two analyses (33 ms is right) | 34 ms | 72 ms; 26 of 6,423 over 50 ms at load 34 |
| Longest time between two passes of the scorer (16 ms is right) | 17 ms | 53 ms |
| Tone heard after the clock says so (median before and after the skip) | 46 to 52 ms | 44 to 54 ms |
| Drop-outs the driver reported | 0 | 0 |

In two of the busy songs the microphone's stream was about 15 ms later at the end than at the start, and no counter showed it.

The traced singing was judged again with the pitch made later. Up to 105 ms more cost at most one beat; about 115 ms more for
the whole song costs these 3,400 points (one song), and so does a single stop of the analysis of 3 s or more. Single stops of up
to 2 s never cost exactly that. So the lost points were no short hiccup. Nothing traced came near either size.
