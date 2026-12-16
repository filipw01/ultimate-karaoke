/** Pure pitch and note functions used by the piano roll editor. */

/** One moment of a pitch line. */
export interface PitchFrame {
  beat: number;
  pitch: number;
}

/** A note as these functions need it; every other field is kept. */
export interface PlacedNote {
  startBeat: number;
  duration: number;
}

export interface PitchedNote extends PlacedNote {
  pitch: number;
}

/** A stretch of frames at about one pitch. */
export interface PitchRun {
  pitch: number;
  frameCount: number;
  startBeat: number;
  endBeat: number;
  duration: number;
}

/** The middle value (the upper one of two), 60 without values. */
export function medianPitch(values: readonly number[] | null | undefined): number {
  if (!values || values.length === 0) return 60;
  return [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)]!;
}

/** The frames in song order, split where they are more than `maxGapBeat` apart or jump more than `maxPitchJump`. */
export function groupPitchFrames<F extends PitchFrame>(
  frames: readonly F[], maxGapBeat = 0.45, maxPitchJump = 2,
): F[][] {
  const groups: F[][] = [];
  let prev: F | undefined;
  for (const cur of [...frames].sort((a, b) => a.beat - b.beat)) {
    const joins = prev && cur.beat - prev.beat <= maxGapBeat && Math.abs(cur.pitch - prev.pitch) <= maxPitchJump;
    if (joins) groups.at(-1)!.push(cur);
    else groups.push([cur]);
    prev = cur;
  }
  return groups;
}

/** Notes closer than `maxGapBeat` and `maxPitchJump` joined into one, at their average pitch. Changes the notes it
 * joins into (the first of each group). */
export function mergePlaceholderNotes<N extends PitchedNote>(
  inputNotes: readonly N[], maxGapBeat = 0.35, maxPitchJump = 3,
): N[] {
  const merged: N[] = [];
  for (const cur of [...inputNotes].sort((a, b) => a.startBeat - b.startBeat)) {
    const prev = merged.at(-1);
    const prevEnd = prev ? prev.startBeat + prev.duration : 0;
    if (prev && cur.startBeat - prevEnd <= maxGapBeat && Math.abs(cur.pitch - prev.pitch) <= maxPitchJump) {
      prev.duration = Math.max(prevEnd, cur.startBeat + cur.duration) - prev.startBeat;
      prev.pitch = Math.round((prev.pitch + cur.pitch) / 2);
    } else {
      merged.push(cur);
    }
  }
  return merged;
}

/** The parts of the placeholders that no fixed note covers, in whole beats. `dropped`: placeholders with nothing left,
 * `split`: placeholders cut in two or more (the parts keep the placeholder's id). */
export function trimPlaceholdersAgainstNotes<N extends PlacedNote>(
  placeholders: readonly N[], fixedNotes: readonly PlacedNote[],
): { trimmed: N[]; dropped: number; split: number } {
  const blockers = fixedNotes
    .map(note => ({ startBeat: note.startBeat, endBeat: note.startBeat + note.duration }))
    .sort((a, b) => a.startBeat - b.startBeat);

  let dropped = 0;
  let split = 0;
  const trimmed: N[] = [];

  for (const note of placeholders) {
    let segments = [{ startBeat: note.startBeat, endBeat: note.startBeat + note.duration }];

    for (const blocker of blockers) {
      segments = segments.flatMap(segment => {
        if (blocker.endBeat <= segment.startBeat || blocker.startBeat >= segment.endBeat) return [segment];
        const left = [];
        if (blocker.startBeat > segment.startBeat) left.push({ startBeat: segment.startBeat, endBeat: blocker.startBeat });
        if (blocker.endBeat < segment.endBeat) left.push({ startBeat: blocker.endBeat, endBeat: segment.endBeat });
        return left;
      });
    }

    const kept = segments
      .map(segment => ({ startBeat: Math.floor(segment.startBeat), endBeat: Math.ceil(segment.endBeat) }))
      .filter(segment => segment.endBeat - segment.startBeat >= 1);

    if (kept.length === 0) dropped += 1;
    if (kept.length > 1) split += 1;
    for (const segment of kept) {
      trimmed.push({ ...note, startBeat: segment.startBeat, duration: segment.endBeat - segment.startBeat });
    }
  }

  return { trimmed, dropped, split };
}

/** The pitch runs of the frames: all of them (`runStats`), those long enough to count (`stableRuns`), and the groups a
 * note there should be split into (`splitGroups`). `vtBeatGap` is the distance of two frames in beats. */
export function buildPitchSplitGroups(
  frames: readonly PitchFrame[], startBeat: number, endBeat: number, vtBeatGap: number,
): { runStats: PitchRun[]; stableRuns: PitchRun[]; splitGroups: PitchRun[] } {
  const runs: { pitch: number; frames: PitchFrame[] }[] = [];
  let prevFrame: PitchFrame | undefined;
  for (const cur of [...frames].sort((a, b) => a.beat - b.beat)) {
    const current = runs.at(-1);
    // Frames are sampled on a coarse beat grid (~0.8 beat spacing at current BPM),
    // so allow bigger continuity gaps and +/-1 semitone jitter inside a run.
    if (current && prevFrame && Math.abs(cur.pitch - current.pitch) <= 1 && cur.beat - prevFrame.beat <= 1.35) {
      current.frames.push(cur);
    } else {
      runs.push({ pitch: cur.pitch, frames: [cur] });
    }
    prevFrame = cur;
  }

  const runStats = runs.map((run): PitchRun => {
    const runStart = Math.round(Math.max(startBeat, run.frames[0]!.beat));
    const runEnd = Math.round(Math.min(endBeat, run.frames.at(-1)!.beat + vtBeatGap));
    return {
      pitch: medianPitch(run.frames.map(f => f.pitch)),
      frameCount: run.frames.length,
      startBeat: runStart,
      endBeat: runEnd,
      duration: Math.max(1, runEnd - runStart),
    };
  });

  const stableRuns = runStats.filter(run => run.frameCount >= 2 && run.duration >= 2);
  const splitGroups: PitchRun[] = [];
  for (const run of stableRuns) {
    const prev = splitGroups.at(-1);
    if (!prev || (Math.abs(run.pitch - prev.pitch) >= 2 && run.startBeat - prev.startBeat >= 3)) {
      splitGroups.push({ ...run });
    } else {
      // Merge unstable continuation into previous run.
      prev.endBeat = Math.max(prev.endBeat, run.endBeat);
      prev.duration = Math.max(1, prev.endBeat - prev.startBeat);
    }
  }

  return { runStats, stableRuns, splitGroups };
}

/** Placeholders whose pitch changes clearly, split into one note per pitch. `split`: how many were split. */
export function splitPlaceholderNotesByPitchRuns<N extends PitchedNote & { syllable: string }>(
  placeholders: readonly N[], framePool: readonly PitchFrame[], startBeat: number, endBeat: number, vtBeatGap: number,
): { notes: N[]; split: number } {
  const notes: N[] = [];
  let split = 0;

  for (const note of [...placeholders].sort((a, b) => a.startBeat - b.startBeat)) {
    const noteStart = Math.round(Math.max(startBeat, note.startBeat));
    const noteEnd = Math.round(Math.min(endBeat, note.startBeat + note.duration));
    const noteFrames = framePool.filter(f => f.beat >= noteStart && f.beat <= noteEnd);
    const { splitGroups } = buildPitchSplitGroups(noteFrames, noteStart, noteEnd, vtBeatGap);

    if (splitGroups.length < 2) {
      notes.push(note);
      continue;
    }

    split += 1;
    for (const [i, group] of splitGroups.entries()) {
      const nextGroup = splitGroups[i + 1];
      const rawEnd = group.startBeat
        + Math.max(1, (group.endBeat - group.startBeat) + Math.max(0, Math.round(vtBeatGap)));
      // Prevent overlap between split placeholder segments.
      const clippedEnd = nextGroup ? Math.min(rawEnd, nextGroup.startBeat) : rawEnd;
      notes.push({
        ...note,
        startBeat: group.startBeat,
        duration: Math.max(1, clippedEnd - group.startBeat),
        pitch: group.pitch,
        syllable: '... ',
      });
    }
  }

  return { notes, split };
}
