import type { EngineDownload, ProcessingStep, RetryRequest, StepSettingsChanges } from "@uk/engine-client";
import { fades } from "@uk/sofa";
import { For, Show, createEffect, createMemo, createSignal, onSettled } from "solid-js";
import { attempt, tip, view } from "../app-state";
import { type AudioFile, commands, tauriEvents } from "../bindings";
import { onBack } from "../shell/places";
import { t } from "../texts";
import { Toggle } from "../ui/controls";
import { Icon } from "../ui/icon";
import { ask, client, reasonFor } from "./engine";
import { type Job, STEPS, type StepValues, countSteps, doubtsIn, helpsFor, isEmpty, lacksText, linksIn, seconds, withSetting, withWhisper } from "./jobs";
import { Downloads, sizeOf } from "./downloads";
import { agree } from "./fetching";
import { Lyrics, writeByHand } from "./panels";
import { LanguageField, StepFields } from "./settings-fields";
import { type Names, jobs, retry, setFixing } from "./state";
import { lookText, reasonText, shortReason, usdbText } from "./status";

const WITH_SETTINGS: readonly ProcessingStep[] = ["separate", "lyrics", "pitch", "align", "notes"];

type Preview = { rerun: [ProcessingStep, number][]; reused: [ProcessingStep, number][]; error?: string };

/** In the right half of the Workshop: what went wrong, what can be done otherwise, and what runs again. For one song or for several in the same way. */
export function FixSongs(props: { sessions: readonly string[] }) {
  // A song that went on meanwhile is no longer here
  const songs = createMemo(() => jobs().filter((job) => props.sessions.includes(job.item.id) && (job.state === "attention" || job.state === "done")));
  const only = createMemo(() => (songs().length === 1 ? songs()[0] : undefined));
  const [changes, setChanges] = createSignal<StepSettingsChanges>({});
  const [names, setNames] = createSignal<ReadonlyMap<string, Names>>(new Map());
  const [file, setFile] = createSignal<AudioFile | undefined>(undefined);
  const [link, setLink] = createSignal("");
  const [replaceDone, setReplaceDone] = createSignal(false);
  const [preview, setPreview] = createSignal<Preview | undefined>(undefined);
  const [busy, setBusy] = createSignal(false);
  const [toGet, setToGet] = createSignal<readonly EngineDownload[]>([]);
  const [isPicking, setPicking] = createSignal(false);
  const close = () => setFixing(undefined);
  onBack(() => view() === "workshop" && (close(), true));

  let title!: HTMLHeadingElement;
  onSettled(() => {
    // Whoever uses the keyboard goes on here, and back at the song when it closes
    const before = document.activeElement;
    title.focus({ preventScroll: true });
    return () => before instanceof HTMLElement && before.isConnected && before.focus({ preventScroll: true });
  });
  // Nothing left to fix
  createEffect(() => songs().length === 0, (none) => void (none && close()));

  // A file dropped here is the audio that could not be downloaded
  onSettled(() => {
    const drop = tauriEvents.dragDrop.listen(({ payload }) => {
      if (only()?.reason !== "download") return;
      void attempt(commands.findAudio(payload.paths)).then((files) => files?.[0] && setFile(files[0]));
    });
    return () => void drop.then((stop) => stop());
  });

  const helps = createMemo(() => [...new Set(songs().flatMap(helpsFor))].filter((step) => WITH_SETTINGS.includes(step)));
  const others = createMemo(() => WITH_SETTINGS.filter((step) => !helps().includes(step)));
  const nameless = createMemo(() => songs().filter((job) => job.reason === "names"));
  const finished = createMemo(() => songs().some((job) => job.item.song_path && !job.item.draft));
  /** The song's own settings; for several songs they may differ, so none are shown. */
  const own = createMemo((): StepValues | undefined => only() && Object.fromEntries(only()!.item.steps.map((step) => [step.step, step.settings])));
  const withCharts = () => songs().every((job) => job.item.library_chart || job.song?.chart);
  /** For the downloads: the song as it would be made now. */
  const merged = createMemo((): StepValues => {
    const chosen = withWhisper(changes(), own()) as StepValues;
    return Object.fromEntries(WITH_SETTINGS.map((step) => [step, { ...own()?.[step], ...chosen[step] }]));
  });
  const languages = createMemo(() =>
    songs().map((job): [string, string] => {
      const { language, language2 } = { ...job.item.steps.find((step) => step.step === "lyrics")?.settings, ...changes().lyrics } as Record<string, string>;
      return [language ?? "en", language2 ?? ""];
    }));
  const request = createMemo((): RetryRequest => {
    const url = linksIn(link())[0];
    const chosen = withWhisper(changes(), own());
    const settings = url && !file() ? withSetting(chosen, "download", "url", url) : chosen;
    // With a file the engine goes on after the download
    const from = file() ? undefined : startOf(songs());
    return { ...(from && { from_step: from }), ...(isEmpty(settings) ? {} : { settings }), ...(replaceDone() && { replace_done: true }) };
  });

  // What the engine would do with it. An answer to an older question is dropped.
  const question = createMemo(() => JSON.stringify([songs().map((job) => job.item.id), request(), file()?.path]));
  createEffect(question, () => {
    let wanted = true;
    const timer = setTimeout(() => void look().then((next) => wanted && setPreview(next)), 150);
    return () => {
      wanted = false;
      clearTimeout(timer);
    };
  });
  const look = async (): Promise<Preview | undefined> => {
    const engine = client();
    if (!engine || lacksText(changes())) return undefined;
    if (file()) return { rerun: STEPS.slice(1).map((step) => [step, 1]), reused: [] };
    try {
      const plans = await Promise.all(songs().map((job) => engine.planQueueRetry(job.item.id, { ...request(), replace_done: true })));
      return { rerun: countSteps(plans.map((plan) => plan.rerun)), reused: countSteps(plans.map((plan) => plan.reused)) };
    } catch (error) {
      return { rerun: [], reused: [], error: reasonFor(error) };
    }
  };

  const named = (job: Job) => names().get(job.item.id) ?? { artist: job.item.artist ?? "", title: job.item.title ?? "" };
  const setName = (job: Job, change: Partial<Names>) => setNames((all) => new Map(all).set(job.item.id, { ...named(job), ...change }));
  const ready = () =>
    songs().length > 0 && !busy() && !lacksText(changes()) && (!finished() || replaceDone()) && (!link().trim() || linksIn(link()).length === 1) &&
    nameless().every((job) => named(job).artist.trim() && named(job).title.trim());

  const editLyrics = async () => {
    const song = await ask((engine) => engine.resumeSession(only()!.item.id));
    if (!song) return;
    const text = song.lyrics ?? "";
    setChanges((now) => ({ ...now, lyrics: { ...now.lyrics, source: "text", text, hyphenated: text !== "" } }));
  };

  /** Nobody finds the words, or they do not fit the voice. */
  const canWriteByHand = () => only()?.state === "attention" && ["no_lyrics", "no_words", "no_subtitles", "alignment"].includes(only()!.reason ?? "");
  const byHand = async () => {
    setBusy(true);
    const [language, language2] = languages()[0]!;
    const written = await writeByHand(only()!.item.id, { ...named(only()!), language, language2 });
    setBusy(false);
    if (written) close();
  };

  const queueAgain = async () => {
    setBusy(true);
    agree(toGet());
    const audio = file();
    const sessions = songs().map((job) => job.item.id);
    const again = request();
    const own = new Map(nameless().map((job) => [job.item.id, named(job)] as const));
    const uploaded = !audio || (await attempt(commands.uploadMix(sessions[0]!, audio.path).then(() => true)));
    const taken = uploaded && (await retry(sessions, again, own));
    setBusy(false);
    if (taken) close();
  };

  return (
    <section class="fix-songs" aria-label={t("fix.title")}>
      <header>
        <h2 tabindex={-1} ref={(element) => (title = element)}>{only() ? only()!.name : t("fix.title_many", songs().length)}</h2>
        <button type="button" class="ukc-pill ukc-round" data-do="close-fix" aria-label={t("details.close")} title={tip(t("details.close"))} onClick={close}>
          <Icon name="close" />
        </button>
      </header>
      <div class="fix-body ukc-scroll" ref={fades}>
        <Show when={only()} fallback={<Many songs={songs()} />}>
          {(job) => <One job={job()} />}
        </Show>

        <For each={nameless()} keyed={(job) => job.item.id}>
          {(job) => (
            <div class="setting names">
              <Show when={!only()}>
                <span class="ellipsis">{job().name}</span>
              </Show>
              <label>
                <span class="label">{t("column.artist")}</span>
                <input class="text" data-name="artist" value={named(job()).artist} onInput={(event) => setName(job(), { artist: event.currentTarget.value })} />
              </label>
              <label>
                <span class="label">{t("column.title")}</span>
                <input class="text" data-name="title" value={named(job()).title} onInput={(event) => setName(job(), { title: event.currentTarget.value })} />
              </label>
            </div>
          )}
        </For>

        <Show when={only()?.reason === "download"}>
          <span class="label">{t("fix.other_audio")}</span>
          <div class="setting">
            <input class="text wide" data-name="link" placeholder={t("fix.other_link")} spellcheck={false} value={link()} disabled={!!file()}
              onInput={(event) => setLink(event.currentTarget.value)} />
            <button type="button" class="button"
              onClick={() => void attempt(commands.chooseAudio(t("add.choose_files"), false)).then((files) => files?.[0] && setFile(files[0]))}>
              {t("fix.own_file")}
            </button>
          </div>
          <Show when={file()}>
            {(audio) => (
              <div class="entry">
                <Icon name="note" class="md" />
                <span class="ellipsis">{audio().name}</span>
                <button type="button" class="icon-button" aria-label={t("queue.remove")} onClick={() => setFile(undefined)}>
                  <Icon name="close" class="md" />
                </button>
              </div>
            )}
          </Show>
        </Show>

        <Show when={helps().length}>
          <span class="label">{t("fix.what_helps")}</span>
          <StepFields steps={helps()} own={own()} changes={changes()} change={setChanges} withText={!!only()} withChart={withCharts()} />
          <Show when={helps().includes("lyrics")}>
            <LanguageField label="details.field_language" value={String(changes().lyrics?.language ?? own()?.lyrics?.language ?? "en")}
              change={(code) => setChanges((now) => withSetting(now, "lyrics", "language", code))} />
          </Show>
        </Show>
        <Show when={only() && changes().lyrics?.source !== "text" && (reached(only()!, "lyrics") || helps().includes("lyrics"))}>
          <div class="row-of-buttons">
            <button type="button" class="button" data-do="lyrics" disabled={!reached(only()!, "lyrics")} onClick={() => void editLyrics()}>
              <Icon name="edit" class="md" />
              {t("fix.edit_lyrics")}
            </button>
            <button type="button" class="button" data-do="lrclib" onClick={() => setPicking(true)}>
              <Icon name="search" class="md" />
              {t("create.lyrics")}
            </button>
          </div>
        </Show>
        <Show when={isPicking() && only()}>
          {(job) => (
            <Lyrics
              session={job().item.id}
              artist={named(job()).artist}
              title={named(job()).title}
              match={job().item.lyrics_match}
              use={({ text }) => void setChanges((now) => ({ ...now, lyrics: { ...now.lyrics, source: "text", text, hyphenated: false } }))}
              close={() => setPicking(false)}
            />
          )}
        </Show>
        <Show when={canWriteByHand()}>
          <div class="setting">
            <span class="muted small">{t("create.empty_about")}</span>
            <button type="button" class="button" data-do="by-hand" disabled={busy()} onClick={() => void byHand()}>{t("create.empty")}</button>
          </div>
        </Show>
        <Downloads languages={languages()} settings={merged()} link={!!link().trim() && !file()} found={setToGet} />
        <details>
          <summary>{t("fix.other_settings")}</summary>
          <StepFields steps={others()} own={own()} changes={changes()} change={setChanges} withText={!!only()} withChart={withCharts()} />
        </details>
        <Show when={finished()}>
          <div class="setting">
            <span>{t("add.replace_done")}</span>
            <Toggle label={t("add.replace_done")} on={replaceDone()} change={setReplaceDone} />
          </div>
        </Show>

        <Show when={preview()}>
          {(plan) => (
            <div class="plan">
              <Show when={!plan().error} fallback={<p class="bad">{plan().error}</p>}>
                <Steps label={t("fix.runs_again")} steps={plan().rerun} of={songs().length} class="rerun" />
                <Steps label={t("fix.kept")} steps={plan().reused} of={songs().length} class="reused" />
              </Show>
            </div>
          )}
        </Show>
      </div>
      <div class="ukc-acts">
        <button type="button" class="ukc-pill on" data-do="retry" disabled={!ready()} onClick={() => void queueAgain()}>
          <Icon name="refresh" class="md" />
          {toGet().length ? t("set.accept_queue", sizeOf(toGet())) : only() ? t("fix.queue_retry") : t("fix.queue_retry_n", songs().length)}
        </button>
        <button type="button" class="ukc-pill" data-do="cancel-fix" onClick={close}>{t("window.cancel")}</button>
      </div>
    </section>
  );
}

const reached = (job: Job, step: ProcessingStep) => job.item.steps.find((s) => s.step === step)?.state === "done";

/** Left to the engine where every song has a failed step; a finished song only has to be saved, or starts at its lyrics. */
function startOf(songs: readonly Job[]): ProcessingStep | undefined {
  if (songs.some((job) => job.item.state === "failed")) return undefined;
  return songs.some((job) => job.reason === "not_saved") ? "write" : "lyrics";
}

function Steps(props: { label: string; steps: [ProcessingStep, number][]; of: number; class: string }) {
  return (
    <Show when={props.steps.length}>
      <div class={props.class}>
        <span class="label">{props.label}</span>
        <div class="chips">
          <For each={props.steps} keyed={([step]) => step}>
            {(entry) => (
              <span class="chip" data-step={entry()[0]}>
                {t(`step.${entry()[0]}`)}
                {props.of > 1 ? ` ${entry()[1]}` : ""}
              </span>
            )}
          </For>
        </div>
      </div>
    </Show>
  );
}

const STATE_ICONS = { waiting: "schedule", running: "play", done: "check", failed: "warning", skipped: "check" } as const;

function One(props: { job: Job }) {
  const log = () => props.job.item.steps.find((step) => step.state === "failed")?.log;
  return (
    <>
      <Show when={props.job.state === "attention"}>
        <div class="what">
          <Icon name="warning" class="bad" />
          <div>
            <strong>{reasonText(props.job)}</strong>
            <p class="muted small">{props.job.error}</p>
          </div>
        </div>
      </Show>
      <Show when={doubtsIn(props.job.item).length > 0}>
        <p class="bad small look">{lookText(doubtsIn(props.job.item))}</p>
      </Show>
      <Show when={usdbText(props.job.item)}>{(text) => <p class="muted small">{text()}</p>}</Show>
      <ol class="steps">
        <For each={props.job.item.steps} keyed={(step) => step.step}>
          {(step) => (
            <li class={step().state} data-step={step().step} title={tip(step().reused ? t("fix.was_kept") : step().state === "skipped" ? t("fix.was_skipped") : undefined)}>
              <Icon name={STATE_ICONS[step().state]} class="md" />
              <span class="ellipsis">{t(`step.${step().step}`)}</span>
              <span class="muted small">{step().seconds === null ? "" : seconds(step().seconds!)}</span>
            </li>
          )}
        </For>
      </ol>
      <Show when={log()?.length}>
        <details>
          <summary>{t("fix.log")}</summary>
          <pre>{log()!.join("\n")}</pre>
        </details>
      </Show>
    </>
  );
}

function Many(props: { songs: readonly Job[] }) {
  return (
    <div class="many">
      <For each={props.songs} keyed={(job) => job.item.id}>
        {(job) => (
          <div class="entry">
            <Icon name="warning" class="md bad" />
            <span class="ellipsis">{job().name}</span>
            <span class="muted small ellipsis" title={tip(job().error)}>{shortReason(job())}</span>
          </div>
        )}
      </For>
    </div>
  );
}
