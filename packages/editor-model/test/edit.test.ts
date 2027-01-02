import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { chartProblems } from '@uk/chart';
import {
  deleteNotes, endTyping, fixSpaces, insertBreak, insertNote, linkSingers, mergeNote, mergePartner, moveBoundary, moveBreak, moveNotes,
  nextLyric, noteFromTrace, noteTypeOf, nudgeBreak, replaceRange, resizeNote, secondsOf, setActiveSinger, setLength, setLyric, setNoteType, setText, setWordEnd,
  splitByPitch, splitNote, touchingPair, undo,
} from '../src/index.ts';
import type { EditorState, NoteType } from '../src/index.ts';
import { notice, open, select, selected, show, steps } from './helpers.ts';

const solo = open([': 0 4 60 Hel', ': 4 4 62 lo_', '- 9', '* 10 4 64 world_']);
/** 3 s: beats -20 to 40. */
const short = open([': 0 4 60 a', ': 30 4 62 b'], { audio_duration: 3 });

const unchanged = (state: EditorState, command: (state: EditorState) => EditorState) => assert.equal(command(state), state);

describe('moving', () => {
  test('the selected notes by beats and semitones, as one undo step', () => {
    const state = moveNotes(select(solo, 0, 1), { beats: 2, pitch: -1 });
    assert.deepEqual(show(state), [': 2 4 59 Hel', ': 6 4 61 lo_', '- 9', '* 10 4 64 world_']);
    assert.deepEqual([selected(state), steps(state), state.revision], [[0, 1], 1, 1]);
  });

  test('a group stops at the ends of the song, and keeps its distances', () => {
    assert.deepEqual(show(moveNotes(select(short, 0, 1), { beats: 50 })), [': 6 4 60 a', ': 36 4 62 b']);
    assert.deepEqual(show(moveNotes(select(short, 0, 1), { beats: -50 })), [': -20 4 60 a', ': 10 4 62 b']);
  });

  test('what is already past the song\'s end isn\'t pulled back', () => {
    const outside = open([': 100 4 60 a', '- 110'], { audio_duration: 3 });
    unchanged(select(outside, 0), s => moveNotes(s, { beats: 1 }));
    unchanged(select(outside, 0), s => resizeNote(s, 'right', 1));
    unchanged(select(outside, 1), s => nudgeBreak(s, 1));
    assert.deepEqual(show(moveNotes(select(outside, 0), { beats: -1 }))[0], ': 99 4 60 a');
    assert.deepEqual(show(nudgeBreak(select(outside, 1), -1))[1], '- 109');
  });

  test('nothing to do is no undo step', () => {
    unchanged(solo, s => moveNotes(s, { beats: 1 }));
    unchanged(select(solo, 0), s => moveNotes(s, { beats: 0.4 }));
    unchanged(select(short, 1), s => moveNotes(moveNotes(s, {}), {}));
    unchanged(select(solo, 2), s => moveNotes(s, { beats: 1 }));
  });

  test('a note may go over others: the chart\'s check says so, and song order is kept', () => {
    const state = moveNotes(select(solo, 0), { beats: 6 });
    assert.deepEqual(show(state), [': 4 4 62 lo_', ': 6 4 60 Hel', '- 9', '* 10 4 64 world_']);
    assert.equal(chartProblems(state.chart.notes).list[0]?.kind, 'overlap');
  });

  test('pitch has no limit, and works beside moving to the song\'s end', () => {
    assert.deepEqual(show(moveNotes(select(short, 1), { beats: 99, pitch: 24 })), [': 0 4 60 a', ': 36 4 86 b']);
  });
});

describe('resizing', () => {
  test('the right edge, one beat at least, up to the song\'s end', () => {
    assert.equal(show(resizeNote(select(solo, 0), 'right', 2))[0], ': 0 6 60 Hel');
    assert.equal(show(resizeNote(select(solo, 0), 'right', -9))[0], ': 0 1 60 Hel');
    assert.equal(show(resizeNote(select(short, 1), 'right', 99))[1], ': 30 10 62 b');
  });

  test('the left edge; the end stays', () => {
    assert.equal(show(resizeNote(select(solo, 1), 'left', 1))[1], ': 5 3 62 lo_');
    assert.equal(show(resizeNote(select(solo, 1), 'left', 9))[1], ': 7 1 62 lo_');
    assert.equal(show(resizeNote(select(short, 0), 'left', -99))[0], ': -20 24 60 a');
  });

  test('only one note', () => {
    unchanged(select(solo, 0, 1), s => resizeNote(s, 'right', 1));
    unchanged(select(solo, 2), s => resizeNote(s, 'right', 1));
    unchanged(select(open([': 0 1 60 a']), 0), s => resizeNote(s, 'right', -1));
  });

  test('the boundary of two notes that touch; both keep a beat', () => {
    const pair = select(solo, 0, 1);
    assert.equal(touchingPair(pair)?.beat, 4);
    assert.deepEqual(show(moveBoundary(pair, 2)).slice(0, 2), [': 0 6 60 Hel', ': 6 2 62 lo_']);
    assert.deepEqual(show(moveBoundary(pair, 9)).slice(0, 2), [': 0 7 60 Hel', ': 7 1 62 lo_']);
    assert.deepEqual(show(moveBoundary(pair, -9)).slice(0, 2), [': 0 1 60 Hel', ': 1 7 62 lo_']);
    unchanged(select(solo, 1, 3), s => moveBoundary(s, 1));
    unchanged(select(solo, 0, 1, 3), s => moveBoundary(s, 1));
  });
});

describe('the length of all selected notes', () => {
  test('the same for all, or each by so much; one undo step', () => {
    const all = select(solo, 0, 1, 3);
    const same = setLength(all, 3);
    assert.deepEqual([show(same), steps(same)], [[': 0 3 60 Hel', ': 4 3 62 lo_', '- 9', '* 10 3 64 world_'], 1]);
    assert.deepEqual(show(setLength(setLength(select(same, 0), 1), { by: 2 }))[0], ': 0 3 60 Hel');
    unchanged(all, s => setLength(s, 4));
    unchanged(solo, s => setLength(s, 3));
  });

  test('one beat at least, and not past the song\'s end', () => {
    assert.deepEqual(show(setLength(select(short, 0, 1), { by: 20 })), [': 0 24 60 a', ': 30 10 62 b']);
    assert.deepEqual(show(setLength(select(short, 0, 1), -5)), [': 0 1 60 a', ': 30 1 62 b']);
  });
});

describe('line breaks', () => {
  const old = open([': 0 4 60 a', '- 5 7', ': 8 4 60 b']);

  test('are moved with their end', () => {
    const line = moveBreak(select(old, 1), 1).chart.notes.find(n => n.id === 1);
    assert.deepEqual([line?.startBeat, line?.type === 'break' && line.endBeat], [6, 8]);
  });

  test('the arrows go from grid line to grid line', () => {
    const beatAfter = (direction: 1 | -1, step: number) =>
      nudgeBreak(select(old, 1), direction, step).chart.notes.find(n => n.id === 1)?.startBeat;
    assert.deepEqual([beatAfter(1, 1), beatAfter(-1, 1), beatAfter(1, 4), beatAfter(-1, 4)], [6, 4, 8, 0]);
  });

  test('stay inside the song, as far as its length is known', () => {
    const inSong = select(open(['- 39'], { audio_duration: 3 }), 0);
    assert.deepEqual(show(nudgeBreak(nudgeBreak(inSong, 1), 1)), ['- 40']);
    assert.deepEqual(show(moveBreak(select(old, 1), 5000))[2], '- 5005');
  });

  test('a new one is selected', () => {
    const state = insertBreak(solo, 20.4);
    assert.deepEqual([show(state).at(-1), selected(state)], ['- 20', [4]]);
  });

  test('in a duet: shared, unless the other singer is singing there', () => {
    const duet = open(['P1', ': 0 4 60 a', ': 20 4 60 c', 'P2', ': 6 8 72 b']);
    assert.ok(show(insertBreak(duet, 16)).includes('- 16 /both'));
    const own = insertBreak(duet, 8);
    assert.ok(show(own).includes('- 8 /1'));
    assert.deepEqual(own.notice, { code: 'breakForOneSinger', singer: 1 });
  });
});

describe('adding and deleting', () => {
  test('a new note: "word", four beats, selected', () => {
    const state = insertNote(solo, { beat: 20.3, pitch: 65 });
    assert.deepEqual([show(state).at(-1), selected(state), steps(state)], [': 20 4 65 word_', [4], 1]);
  });

  test('in a duet it is the active singer\'s', () => {
    const duet = { ...open(['P1', ': 0 4 60 a', 'P2', ': 6 8 72 b']), activeSinger: 2 as const };
    assert.equal(show(insertNote(duet, { beat: 20, pitch: 65 })).at(-1), ': 20 4 65 word_ /2');
  });

  test('deletes notes and line breaks; ids aren\'t used again', () => {
    const state = deleteNotes(select(solo, 2, 3));
    assert.deepEqual([show(state), selected(state)], [[': 0 4 60 Hel', ': 4 4 62 lo_'], 'none']);
    assert.deepEqual(selected(insertNote(state, { beat: 20, pitch: 60 })), [4]);
    unchanged(solo, deleteNotes);
  });

  test('from the vocal trace: the stretch with the pitch that was clicked', () => {
    const frames = [[10, 60], [10.5, 60], [11, 62], [11.5, 62], [12, 62], [12.5, 60]].map(([beat, pitch]) => ({ beat: beat!, pitch: pitch! }));
    assert.deepEqual(noteFromTrace(frames, { beat: 11.6, pitch: 62.4 }), { beat: 11, pitch: 62, duration: 1 });
    assert.deepEqual(noteFromTrace(frames, { beat: 9, pitch: 60 }), { beat: 10, pitch: 60, duration: 1 });
    assert.deepEqual(noteFromTrace(frames, { beat: 11.6, pitch: 62 }, 4), { beat: 12, pitch: 62, duration: 1 });
    assert.equal(noteFromTrace(frames, { beat: 11, pitch: 65 }), null);
    assert.equal(noteFromTrace([], { beat: 11, pitch: 65 }), null);
    const twice = [10, 10.5, 11, 15, 15.5].map(beat => ({ beat, pitch: 60 }));
    assert.deepEqual(noteFromTrace(twice, { beat: 10, pitch: 60 }, 1, 1.25), { beat: 10, pitch: 60, duration: 1 }, 'a pause ends it');
  });
});

describe('splitting', () => {
  test('in the middle; the second part holds the syllable and is selected', () => {
    const state = splitNote(select(open([': 0 5 60 love_']), 0));
    assert.deepEqual([show(state), selected(state)], [[': 0 2 60 love', ': 2 3 60 ~_'], [1]]);
    assert.equal(show(splitNote(select(solo, 0)))[1], ': 2 2 60 ~', 'inside a word there is no space');
  });

  test('at a beat, inside the note', () => {
    const lengths = (beat: number) => splitNote(select(solo, 0), beat).chart.notes.slice(0, 2).map(n => n.startBeat);
    assert.deepEqual([lengths(3), lengths(2.6), lengths(0), lengths(99)], [[0, 3], [0, 3], [0, 1], [0, 3]]);
  });

  test('both parts keep the type and the singer; one beat can\'t be split', () => {
    assert.deepEqual(show(splitNote(select(solo, 3))).slice(-2), ['* 10 2 64 world', '* 12 2 64 ~_']);
    const duet = open(['P1', ': 0 4 60 a', 'P2', ': 0 4 72 b']);
    assert.deepEqual(show(splitNote(select(duet, 1))), [': 0 4 60 a /1', ': 0 2 72 b /2', ': 2 2 72 ~ /2']);
    unchanged(select(open([': 0 1 60 a']), 0), splitNote);
  });

  test('by pitch (the vibrato window)', () => {
    const note = select(open([': 0 8 60 oh_']), 0);
    const segments = [{ end_sec: 1.1, pitch: 60 }, { end_sec: 1.26, pitch: 62.4 }, { end_sec: 1.4, pitch: 60 }];
    const state = splitByPitch(note, segments);
    assert.deepEqual([show(state), selected(state)], [[': 0 2 60 oh', ': 2 3 62 ~', ': 5 3 60 ~_'], [0]]);
    unchanged(note, s => splitByPitch(s, segments.slice(0, 1)));
  });

  test('by pitch: every part has a beat, and there are no more parts than beats', () => {
    const tiny = [1, 2, 3, 4].map(i => ({ end_sec: 1 + i / 1000, pitch: 60 + i }));
    assert.deepEqual(show(splitByPitch(select(open([': 0 3 60 oh']), 0), tiny)), [': 0 1 61 oh', ': 1 1 62 ~', ': 2 1 63 ~']);
    assert.equal(notice(splitByPitch(select(open([': 0 1 60 oh']), 0), tiny)), 'noteTooShort');
  });
});

describe('merging', () => {
  test('with the next or the previous note: the left one\'s pitch and type, both texts', () => {
    const next = mergeNote(select(solo, 0), 1);
    assert.deepEqual([show(next)[0], selected(next)], [': 0 8 60 Hello_', [0]]);
    const previous = mergeNote(select(solo, 1), -1);
    assert.deepEqual([show(previous)[0], selected(previous)], [': 0 8 60 Hello_', [0]]);
  });

  test('over a pause and a line break, which stays', () => {
    const state = mergeNote(select(solo, 1), 1);
    assert.deepEqual(show(state), [': 0 4 60 Hel', ': 4 10 62 loworld_', '- 9']);
    assert.equal(chartProblems(state.chart.notes).list[0]?.kind, 'breakInside');
  });

  test('the longer end counts, and the ends of the song have no partner', () => {
    assert.equal(show(mergeNote(select(open([': 0 10 60 a', ': 2 3 60 b']), 0), 1))[0], ': 0 10 60 ab');
    unchanged(select(solo, 0), s => mergeNote(s, -1));
    unchanged(select(solo, 3), s => mergeNote(s, 1));
    unchanged(select(solo, 2), s => mergeNote(s, 1));
  });

  test('only with a note of the same singer', () => {
    const duet = open(['P1', ': 0 4 60 a', ': 20 4 60 c', 'P2', ': 6 8 72 b']);
    assert.equal(mergePartner(select(duet, 0), 1)?.syllable, 'c');
  });
});

describe('type', () => {
  const types: [NoteType, string][] = [['normal', ':'], ['golden', '*'], ['rap', 'R'], ['goldenRap', 'G'], ['freestyle', 'F']];

  test('all five, for every selected note', () => {
    for (const [type, letter] of types) {
      const state = setNoteType(select(solo, 0, 1, 3), type);
      assert.deepEqual(show(state).filter(line => !line.startsWith('-')).map(line => line[0]), [letter, letter, letter]);
      assert.equal(noteTypeOf(state.chart.notes[0] as { startBeat: 0; duration: 4; pitch: 60; syllable: '' }), type);
    }
  });

  test('the type they have is no change', () => {
    unchanged(select(solo, 0, 1), s => setNoteType(s, 'normal'));
    unchanged(select(solo, 2), s => setNoteType(s, 'golden'));
  });
});

describe('text', () => {
  test('typing is one undo step', () => {
    const typed = ['H', 'Hi', 'Hi '].reduce(setText, select(solo, 0));
    assert.deepEqual([show(typed)[0], steps(typed)], [': 0 4 60 Hi_', 1]);
    assert.deepEqual(show(undo(typed)), show(solo));
  });

  test('until the menu closes, or another command runs', () => {
    assert.equal(steps(setText(endTyping(setText(select(solo, 0), 'H')), 'Hi')), 2);
    assert.equal(steps(setText(moveNotes(setText(select(solo, 0), 'H'), { beats: 1 }), 'Hi')), 3);
  });

  test('odd spaces and invisible characters are cleaned', () => {
    assert.equal(show(setText(select(solo, 0), 'a ​b  c'))[0], ': 0 4 60 a_b_c');
    unchanged(select(solo, 0), s => setText(s, 'Hel​'));
  });

  test('the end of a word', () => {
    assert.equal(show(setWordEnd(select(solo, 0), true))[0], ': 0 4 60 Hel_');
    assert.equal(show(setWordEnd(select(solo, 1), false))[1], ': 4 4 62 lo');
    unchanged(select(solo, 1), s => setWordEnd(s, true));
  });
});

describe('writing on the notes', () => {
  const line = open([': 0 2 60 Hel', ': 2 2 60 lo_', '- 5', ': 6 2 60 world', ': 8 2 62 ~', ': 10 2 60 ~_', ': 14 2 60 end_']);
  const written = (state: EditorState, id: number, text: string) => show(setLyric(state, id, text));

  test('a word ends where it ended; each note is one undo step', () => {
    const state = setLyric(setLyric(line, 0, 'Hal'), 1, 'li');
    assert.deepEqual([show(state).slice(0, 2), steps(state)], [[': 0 2 60 Hal', ': 2 2 60 li_'], 2]);
    assert.deepEqual(show(undo(state)).slice(0, 2), [': 0 2 60 Hal', ': 2 2 60 lo_']);
    for (const text of ['lo', 'lo ', ' lo\u200b']) unchanged(line, s => setLyric(s, 1, text));
  });

  test('a space typed at its end ends the word, behind the notes that hold it', () => {
    assert.equal(written(line, 0, 'Oh ')[0], ': 0 2 60 Oh_');
    unchanged(line, s => setLyric(s, 5, '~'));
    const held = open([': 0 2 60 world', ': 2 2 62 ~', ': 4 2 60 ~', ': 6 2 60 end']);
    const ended = setLyric(held, 0, 'word ');
    assert.deepEqual([show(ended), steps(ended)], [[': 0 2 60 word', ': 2 2 62 ~', ': 4 2 60 ~_', ': 6 2 60 end'], 1]);
  });

  test('held notes stay when the syllable before them changes; nothing typed holds it', () => {
    assert.deepEqual(written(line, 3, 'moon').slice(3, 6), [': 6 2 60 moon', ': 8 2 62 ~', ': 10 2 60 ~_']);
    assert.equal(written(line, 1, ' ')[1], ': 2 2 60 ~_');
  });

  test('a space in front, as in old charts, stays there', () => {
    assert.deepEqual(written(open([': 0 2 60 my', ': 2 2 60 _love']), 1, 'dog'), [': 0 2 60 my', ': 2 2 60 _dog']);
  });

  test('the next syllable: over line breaks and held notes, not past the ends', () => {
    const next = (id: number, direction: 1 | -1) => nextLyric(line, id, direction)?.id ?? null;
    assert.deepEqual([next(0, 1), next(1, 1), next(3, 1), next(6, 1), next(6, -1), next(4, -1), next(0, -1)], [1, 3, 6, null, 3, 3, null]);
  });

  test('in a duet along one singer and what both sing; whose a note is stays', () => {
    const duet = linkSingers(select(open(['P1', ': 0 4 60 a', ': 8 4 60 c', 'P2', ': 4 4 72 b']), 0));
    const ids = (state: EditorState) => state.chart.notes.map(n => n.id);
    const [a, b, c] = ids(duet) as [number, number, number];
    assert.equal(nextLyric(duet, a, 1)?.id, c);
    assert.equal(nextLyric(setActiveSinger(duet, 2), a, 1)?.id, b);
    assert.deepEqual(show(setLyric(duet, a, 'x')), show(duet).map((text, i) => (i ? text : text.replace(' a', ' x'))));
    unchanged(duet, s => setLyric(s, b, 'not mine'));
  });
});

describe('Fix spaces', () => {
  test('a space before a syllable goes behind the one before', () => {
    const state = fixSpaces(open([': 0 2 60 my', ': 2 2 60 _love', '- 5', ': 6 2 60 _is_', ': 8 2 60 _here']));
    assert.deepEqual(show(state), [': 0 2 60 my_', ': 2 2 60 love_', '- 5', ': 6 2 60 is_', ': 8 2 60 here']);
    assert.deepEqual([state.notice, steps(state)], [{ code: 'spacesFixed', count: 3 }, 1]);
  });

  test('the first syllable just loses it; nothing to fix is no undo step', () => {
    assert.deepEqual(show(fixSpaces(open([': 0 2 60 _my']))), [': 0 2 60 my']);
    const state = fixSpaces(solo);
    assert.deepEqual([state.notice, steps(state), state.revision], [{ code: 'spacesFixed', count: 0 }, 0, 0]);
  });

  test('in a duet the space goes to the same singer\'s syllable', () => {
    const state = fixSpaces(open(['P1', ': 0 2 60 my', ': 8 2 60 _love', 'P2', ': 4 2 72 you']));
    assert.deepEqual(show(state), [': 0 2 60 my_ /1', ': 4 2 72 you /2', ': 8 2 60 love /1']);
  });
});

describe('generated notes', () => {
  const body = (startBeat: number, syllable: string) => ({ startBeat, duration: 2, pitch: 70, syllable });

  test('replace the notes and line breaks of the range', () => {
    const state = replaceRange(solo, { startMs: 1200, endMs: 1500 }, { notes: [body(4, 'new'), body(7, 'er ')], syllable_timings: [] });
    assert.deepEqual(show(state), [': 0 4 60 Hel', ': 4 2 70 new', ': 7 2 70 er_', '* 10 4 64 world_']);
    assert.deepEqual([state.notice, selected(state), steps(state)], [{ code: 'generated', count: 2 }, [4], 1]);
  });

  test('the engine\'s seconds count more than its beats', () => {
    const state = replaceRange(solo, { startMs: 1200, endMs: 1500 }, {
      notes: [body(400, 'new')], syllable_timings: [{ start: 1.25, end: 1.4 }],
    });
    assert.equal(show(state)[1], ': 5 3 70 new');
  });

  test('all beside the range: moved to its start', () => {
    const state = replaceRange(solo, { startMs: 1200, endMs: 1500 }, {
      notes: [body(100, 'a'), { type: 'break', startBeat: 103, endBeat: 104 }, body(105, 'b')], syllable_timings: [],
    });
    assert.deepEqual(show(state), [': 0 4 60 Hel', ': 4 2 70 a', '- 7', ': 9 2 70 b', '* 10 4 64 world_']);
  });

  test('in a duet only the active singer\'s are replaced; a linked one stays the other\'s', () => {
    const duet = open(['P1', ': 0 4 60 a', ': 4 4 60 both', 'P2', ': 0 4 72 b', ': 4 4 60 both']);
    const state = replaceRange(duet, { startMs: 1000, endMs: 1400 }, { notes: [body(0, 'new')], syllable_timings: [] });
    assert.deepEqual(show(state).sort(), [': 0 2 70 new /1', ': 0 4 72 b /2', ': 4 4 60 both /2']);
  });

  test('no notes: refused', () => {
    const state = replaceRange(solo, { startMs: 0, endMs: 9000 }, { notes: [], syllable_timings: [] });
    assert.deepEqual([notice(state), state.chart === solo.chart], ['noNotes', true]);
  });
});

test('a note\'s length in seconds', () => {
  const note = solo.chart.notes[0];
  assert.equal(note && note.type !== 'break' && secondsOf(solo, note), 0.2);
});
