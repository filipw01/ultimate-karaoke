/**
 * "Retry…" in the processing queue: the steps and choices it offers, and the request it sends
 * (backend/services/pipeline_steps.py has all of them; docs/architecture/pipeline.md, "Retry from a step").
 */

export const STEP_NAMES = {
  download: 'Download', separate: 'Separate vocals', lyrics: 'Lyrics', tempo: 'Tempo', pitch: 'Pitches',
  align: 'Align lyrics', notes: 'Notes', write: 'Write chart',
};

/** step → its choices: {name, label, options: [[value, label]]}. */
export const CHOICES = {
  separate: [{ name: 'engine', label: 'Separate with', options: [['demucs', 'Demucs'], ['roformer', 'RoFormer (slower, 464 MB download the first time)']] }],
  lyrics: [
    { name: 'source', label: 'Lyrics from', options: [['lrclib', 'LRCLIB'], ['text', 'Text I paste'], ['whisper', 'Whisper, from the vocals'], ['youtube', "The YouTube video's subtitles"], ['chart', "The song's chart"]] },
    { name: 'model', label: 'Whisper model', when: { source: 'whisper' }, options: [['balanced', 'Balanced'], ['fast', 'Fast'], ['large-v3', 'Large (slow)']] },
    { name: 'passage_seconds', label: 'Lines from Whisper', when: { source: 'whisper' }, options: [[null, 'Long (up to 30 seconds)'], [12, 'Medium (up to 12 seconds)'], [8, 'Short (up to 8 seconds)']] },
  ],
  pitch: [{ name: 'engine', label: 'Find pitches with', options: [['fcpe', 'FCPE'], ['pyin', 'PYIN']] }],
  align: [{ name: 'engine', label: 'Align with', options: [['ctc', 'Forced alignment'], ['legacy', 'WhisperX'], ['energy', 'Loudness only']] }],
  notes: [{ name: 'engine', label: 'Find notes with', options: [['game', 'GAME'], ['fcpe', 'The pitch track']] }],
};

const row = (item, step) => item.steps?.find(entry => entry.step === step);

/** Where a retry most likely starts: at the step that failed, else at the first one still to do, else the alignment. */
export function startStep(item) {
  const open = item.steps?.find(entry => entry.state === 'failed') || item.steps?.find(entry => entry.state !== 'done');
  return open?.step || 'align';
}

/** What the dialog shows first for a step: what the step ran with. Lyrics that weren't found: paste them. */
export function initialValues(item, step) {
  const ran = row(item, step);
  const values = {};
  for (const choice of CHOICES[step] || []) values[choice.name] = ran?.settings?.[choice.name] ?? choice.options[0][0];
  if (step === 'lyrics' && ran?.state === 'failed' && item.artist && item.title && values.source === 'lrclib') values.source = 'text';
  return values;
}

/** The body of POST /api/processing-queue/{id}/retry. Only what differs from the last run is a setting of the song; the
 * rest keeps following the app's defaults. */
export function retryRequest(item, step, values, { text = '', url = '', artist = '', title = '', replaceDone = false } = {}) {
  const ran = row(item, step)?.settings || {};
  const settings = {};
  for (const choice of CHOICES[step] || []) {
    if (choice.when && Object.entries(choice.when).some(([name, value]) => values[name] !== value)) continue;
    if (values[choice.name] !== undefined && values[choice.name] !== (ran[choice.name] ?? choice.options[0][0])) {
      settings[choice.name] = values[choice.name];
    }
  }
  if (step === 'lyrics' && values.source === 'text') Object.assign(settings, { source: 'text', text });
  if (step === 'lyrics' && values.source === 'whisper' && Object.keys(settings).length) {   // a source starts over: all of its choices
    settings.source = 'whisper';
    for (const name of ['model', 'passage_seconds']) if (values[name] && values[name] !== 'balanced') settings[name] = values[name];
    if (settings.passage_seconds === null) delete settings.passage_seconds;
  }
  if (step === 'download' && url.trim()) settings.url = url.trim();
  return {
    from_step: step,
    settings: Object.keys(settings).length ? { [step]: settings } : {},
    ...(artist.trim() && !item.artist ? { artist: artist.trim() } : {}),
    ...(title.trim() && !item.title ? { title: title.trim() } : {}),
    ...(replaceDone ? { replace_done: true } : {}),
  };
}

/** "Runs again: …" and "Kept: …" from the server's plan. */
export function planText({ rerun, reused }) {
  const names = steps => steps.map(step => STEP_NAMES[step]).join(', ');
  return { rerun: names(rerun), reused: names(reused) };
}
