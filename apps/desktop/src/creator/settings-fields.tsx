import type { HyphenatedLyrics, ProcessingStep, StepSettingsChanges } from "@uk/engine-client";
import { For, Match, Show, Switch, createMemo, createSignal } from "solid-js";
import { type TextKey, language, t } from "../texts";
import { Dropdown, Toggle } from "../ui/controls";
import { ask } from "./engine";
import { type StepValues, type Value, withSetting } from "./jobs";
import { languageOptions } from "./languages";

type Choice = { value: string; label: string | TextKey };
type Field = { step: ProcessingStep; name: string; label: TextKey; usual: Value; choices?: readonly Choice[]; note?: Partial<Record<string, TextKey>> };

/** What one song can have otherwise (plan, 6.2). Names of programs are the same in every language. */
const FIELDS: readonly Field[] = [
  {
    step: "separate", name: "engine", label: "set.separation", usual: "demucs",
    choices: [{ value: "demucs", label: "Demucs" }, { value: "roformer", label: "Mel-Band RoFormer" }],
    note: { roformer: "set.roformer_note" },
  },
  {
    step: "lyrics", name: "source", label: "set.lyrics", usual: "lrclib",
    choices: [
      { value: "lrclib", label: "LRCLIB" },
      { value: "whisper", label: "set.lyrics_whisper" },
      { value: "youtube", label: "set.lyrics_youtube" },
      { value: "text", label: "set.lyrics_text" },
    ],
  },
  {
    step: "lyrics", name: "model", label: "set.whisper_model", usual: "balanced",
    choices: [{ value: "fast", label: "set.model_fast" }, { value: "balanced", label: "set.model_balanced" }, { value: "large-v3", label: "set.model_best" }],
  },
  { step: "pitch", name: "engine", label: "set.pitch", usual: "fcpe", choices: [{ value: "fcpe", label: "FCPE" }, { value: "pyin", label: "pYIN" }] },
  {
    step: "align", name: "engine", label: "set.align", usual: "ctc",
    choices: [{ value: "ctc", label: "set.align_ctc" }, { value: "legacy", label: "set.align_legacy" }, { value: "energy", label: "set.align_energy" }],
  },
  { step: "notes", name: "engine", label: "set.notes", usual: "game", choices: [{ value: "game", label: "GAME" }, { value: "fcpe", label: "FCPE" }] },
  { step: "notes", name: "melisma", label: "set.melisma", usual: true },
  { step: "notes", name: "hold_notes", label: "set.hold_notes", usual: true },
  { step: "notes", name: "trim_consonants", label: "set.trim_consonants", usual: true },
];

const isKey = (label: string): label is TextKey => label.startsWith("set.");

/** The settings of these steps. `own`: what the song has already; `changes` are over it. */
export function StepFields(props: {
  steps: readonly ProcessingStep[];
  own?: StepValues | undefined;
  changes: StepSettingsChanges;
  change: (changes: StepSettingsChanges) => void;
  /** Pasted lyrics are for one song. */
  withText: boolean;
}) {
  const value = (step: ProcessingStep, name: string) => (props.changes as StepValues)[step]?.[name] ?? props.own?.[step]?.[name];
  const fields = createMemo(() =>
    props.steps.flatMap((step) => FIELDS.filter((f) => f.step === step)).filter((f) => f.name !== "model" || value("lyrics", "source") === "whisper"));
  const set = (field: Pick<Field, "step" | "name">, next: Value) => props.change(withSetting(props.changes, field.step, field.name, next));
  return (
    <For each={fields()} keyed={(field) => `${field.step}.${field.name}`}>
      {(item) => {
        const field = createMemo(item);
        const now = () => value(field().step, field().name) ?? field().usual;
        const options = () =>
          (field().choices ?? [])
            .filter((c) => props.withText || c.value !== "text")
            .map((c) => {
              const label = isKey(c.label) ? t(c.label) : c.label;
              return { value: c.value, label: c.value === field().usual ? t("set.usual", label) : label };
            });
        const note = () => field().note?.[String(now())];
        return (
          <>
            <div class="setting" data-setting={`${field().step}.${field().name}`}>
              <span>{t(field().label)}</span>
              <Show when={field().choices} fallback={<Toggle label={t(field().label)} on={now() === true} change={(on) => set(field(), on)} />}>
                <Dropdown width="280px" options={options()} value={String(now())} change={(next) => set(field(), next)} />
              </Show>
            </div>
            <Show when={note()}>{(key) => <p class="muted small">{t(key())}</p>}</Show>
            <Show when={field().step === "lyrics" && field().name === "source" && now() === "text" && props.withText}>
              <LyricsText
                text={String(value("lyrics", "text") ?? "")}
                hyphenated={value("lyrics", "hyphenated") === true}
                songLanguage={String(value("lyrics", "language") ?? "en")}
                change={(text, hyphenated) =>
                  props.change(withSetting(withSetting(props.changes, "lyrics", "text", text), "lyrics", "hyphenated", hyphenated))}
              />
            </Show>
          </>
        );
      }}
    </For>
  );
}

/** Plain lyrics, one line per phrase. The engine splits them into syllables; the result can be corrected here. */
function LyricsText(props: { text: string; hyphenated: boolean; songLanguage: string; change: (text: string, hyphenated: boolean) => void }) {
  const [split, setSplit] = createSignal<HyphenatedLyrics | undefined>(undefined);
  const hyphenate = async () => {
    const answer = await ask((engine) => engine.hyphenateLyrics(props.text, props.songLanguage));
    if (!answer) return;
    setSplit(answer);
    props.change(answer.hyphenated, true);
  };
  return (
    <div class="lyrics-text">
      <textarea
        class="text"
        rows={12}
        spellcheck={false}
        aria-label={t("set.lyrics_text")}
        placeholder={t("set.text_placeholder")}
        value={props.text}
        onInput={(event) => props.change(event.currentTarget.value, props.hyphenated)}
      />
      <div class="setting">
        <span class="muted small">
          <Switch fallback={t("set.text_about")}>
            <Match when={props.hyphenated && split()}>{(s) => t("set.syllables", s().total_syllables, s().lines.length)}</Match>
            <Match when={props.hyphenated}>{t("set.text_hyphenated")}</Match>
          </Switch>
        </span>
        <button type="button" class="button" disabled={!props.text.trim()} onClick={() => void hyphenate()}>
          {t("set.hyphenate")}
        </button>
      </div>
    </div>
  );
}

/** The language a song is sung in, named in the interface's language. */
export function LanguageField(props: { label: TextKey; value: string; change: (code: string) => void; none?: boolean }) {
  const options = createMemo(() => [...(props.none ? [{ value: "", label: t("set.no_language") }] : []), ...languageOptions(language())]);
  return (
    <div class="setting" data-setting={props.label}>
      <span>{t(props.label)}</span>
      <Dropdown width="280px" options={options()} value={props.value} change={(code) => props.change(code)} />
    </div>
  );
}
