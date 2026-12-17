import { For, Show, createEffect, createSignal } from "solid-js";
import { attempt, mode, tip } from "../app-state";
import { type FileKind, type SongDetails, type SongRow, commands } from "../bindings";
import { KeptVersions } from "../creator/versions";
import { minutes } from "../format";
import { enqueue, failures, load, party } from "../party/state";
import { type TextKey, number, t } from "../texts";
import { Dialog } from "../ui/dialog";
import { Icon } from "../ui/icon";
import { loadPreview } from "../sound/player";
import { pictureOf } from "./picture";
import { changeMark, isAvailable, markOf, numbers, openDetails, sourceLabel, whyUnavailable } from "./state";

const FILE_LABELS: Record<FileKind, TextKey> = {
  Audio: "details.field_audio",
  Vocals: "dj.vocals",
  Instrumental: "dj.instrumental",
  Video: "details.field_video",
  Cover: "details.field_cover",
  Background: "details.field_background",
  Chart: "details.txt_file",
};

type Field = [TextKey | "BPM" | "YouTube", string | number | null | undefined];

/** Everything about one song: what its file says, what is wrong with it, and the DJ's marks. */
export function Details(props: { song: SongRow }) {
  const [details, setDetails] = createSignal<SongDetails | null | undefined>(undefined);
  const [looked, lookAgain] = createSignal(0);
  createEffect(
    () => ({ id: props.song.id, looked: looked() }),
    ({ id }) => {
      let wanted = true;
      void attempt(commands.songDetails(id)).then((answer) => wanted && setDetails(answer ?? null));
      return () => void (wanted = false);
    },
  );

  const mark = () => markOf(props.song.id);
  /** The library knows less about a USDB song than its text does. */
  const song = () => details()?.song ?? props.song;
  const isUsdb = () => props.song.sourceId === "usdb";
  const failure = () => failures().get(props.song.id);
  /** What loading said already is not said twice. */
  const problems = () => details()?.problems.filter((problem) => !failure()?.reason.includes(problem)) ?? [];
  const rating = () => numbers().ratings[props.song.id];
  const stars = (average: number | null | undefined) => average && t("details.stars_of_5", average);
  const songFields = (): Field[] => {
    const more = details();
    const voices = more?.voice1 && more.voice2 ? t("details.duet_names", more.voice1, more.voice2) : t(song().isDuet ? "details.duet" : "details.solo");
    return [
      ["details.field_voices", voices],
      ["details.field_language", song().language],
      ["details.field_genre", song().genre],
      ["details.field_year", song().year],
      ["details.field_edition", song().edition],
      ["details.field_creator", song().creator],
      ["details.field_tags", song().tags],
      ["details.field_ratings", rating()?.count],
      ["details.field_liked", stars(rating()?.liked)],
      ["details.field_accuracy", stars(rating()?.accuracy)],
      ["BPM", song().bpm || undefined],
      ["details.field_comment", more?.comment],
      ["details.field_usdb_id", more?.usdbId],
      ["details.field_usdb_views", more?.usdbViews],
      ["YouTube", more?.youtubeId],
    ];
  };
  const noteFields = (): Field[] => {
    const notes = details()?.notes;
    if (!notes) return [];
    return [
      ["details.field_singing_ends", minutes(notes.singingEndsSec)],
      ["details.field_phrases_notes", `${number(notes.phrases)} / ${number(notes.notes)}`],
      ["details.field_golden", `${Math.round(notes.goldenShare * 100)} %`],
      ["details.field_rap", notes.rapNotes || undefined],
      ["details.field_freestyle", notes.freestyleNotes || undefined],
      ["details.field_pitch_range", notes.lowest && notes.highest ? `${notes.lowest} – ${notes.highest}` : undefined],
    ];
  };

  return (
    <Dialog class="details" title={props.song.title} close={() => openDetails(undefined)}>
      <div class="intro">
        <Show when={details()?.hasPicture} fallback={<div class="picture" />}>
          <img class="picture" alt="" src={pictureOf(props.song.id)} />
        </Show>
        <div>
          <div>{props.song.artist}</div>
          <div>
            <span class={["chip ellipsis", { usdb: props.song.sourceId === "usdb" }]}>{sourceLabel(props.song)}</span>
            <Show when={props.song.isDraft}>
              <span class="small draft"> {t("details.draft")}</span>
            </Show>
          </div>
          <div class="marks">
            <button
              type="button"
              class={["button", { on: mark().favourite }]}
              aria-pressed={mark().favourite ? "true" : "false"}
              title={tip(t("details.favourite_find_rating_filter"))}
              onClick={() => void changeMark(props.song.id, { favourite: !mark().favourite })}
            >
              <Icon name="favourite" class="md favourite" />
              {t("details.favourite")}
            </button>
            <button
              type="button"
              class={["button", { on: mark().broken }]}
              aria-pressed={mark().broken ? "true" : "false"}
              title={tip(t("details.broken_bad_notes_timing"))}
              onClick={() => void changeMark(props.song.id, { broken: !mark().broken })}
            >
              <Icon name="report" class="md" />
              {t("details.broken")}
            </button>
            <button
              type="button"
              class={["button", { on: mark().blacklisted }]}
              aria-pressed={mark().blacklisted ? "true" : "false"}
              title={tip(t("details.blacklist_tip"))}
              onClick={() => void changeMark(props.song.id, { blacklisted: !mark().blacklisted })}
            >
              <Icon name="block" class="md" />
              {t("details.blacklist")}
            </button>
          </div>
          <Show when={mark().broken || mark().note}>
            <input
              class="text"
              placeholder={t("details.what_wrong_e_g")}
              value={mark().note}
              onChange={(event) => void changeMark(props.song.id, { note: event.currentTarget.value })}
            />
          </Show>
        </div>
      </div>

      <div class="body">
        <div>
          <section class="card">
            <span class="label">{t("details.song")}</span>
            <Fields fields={songFields()} />
          </section>
        </div>
        <div>
          <Show when={details()?.notes}>
            <section class="card">
              <span class="label">{t("details.notes")}</span>
              <Fields fields={noteFields()} />
            </section>
          </Show>
          <Show when={mode() === "creator"}>
            <KeptVersions song={props.song} restored={() => lookAgain((times) => times + 1)} />
          </Show>
          <Show when={details()?.files.length}>
            <section class="card">
              <span class="label">{t("details.files")}</span>
              <dl>
                <For each={details()?.files}>
                  {(file) => (
                    <>
                      <dt>{t(FILE_LABELS[file.kind])}</dt>
                      <dd class={{ bad: !file.exists }}>
                        {file.exists ? "✓" : "✗"} {file.name}
                      </dd>
                    </>
                  )}
                </For>
              </dl>
            </section>
          </Show>
          <Show when={details()} fallback={<p class="muted">{details() === undefined ? t(isUsdb() ? "details.loading_text" : "details.loading") : ""}</p>}>
            <section class="card">
              <span class="label">{t("details.problems")}</span>
              <Show when={failure()}>
                {(failure) => <p class="small bad">{t("details.load_failed", failure().atMs, failure().reason)}</p>}
              </Show>
              <Show when={problems().length} fallback={!failure() && <span class="small">{t("details.no_problems_found_song")}</span>}>
                <ul>
                  <For each={problems()}>{(problem) => <li>{problem}</li>}</For>
                </ul>
              </Show>
            </section>
          </Show>
        </div>
        <Show when={details()?.textError}>{(error) => <p class="wide bad">{error()}</p>}</Show>
        <Show when={details()?.text}>
          {(text) => (
            <section class="card wide">
              <div class="setting">
                <span class="label">{t("details.txt_file")}</span>
                <button
                  type="button"
                  class="button plain"
                  title={tip(t("details.copy_whole_song_text"))}
                  onClick={() => void attempt(navigator.clipboard.writeText(text()))}
                >
                  <Icon name="copy" class="sm" />
                  {t("details.copy")}
                </button>
              </div>
              <pre>{text()}</pre>
            </section>
          )}
        </Show>
      </div>

      <div class="foot">
        <Show
          when={isUsdb()}
          fallback={(
            <button type="button" class="button" onClick={() => void attempt(commands.showSongInFolder(props.song.id))}>
              <Icon name="folder" class="md" />
              {t("app.show_in_folder")}
            </button>
          )}
        >
          <button type="button" class="button" title={tip(t("details.open_song_s_page"))} onClick={() => void attempt(commands.openSongOnUsdb(props.song.id))}>
            {t("details.open_usdb")}
          </button>
        </Show>
        <Show when={details()?.youtubeId}>
          <button
            type="button"
            class="button"
            title={tip(t("details.open_song_s_video"))}
            onClick={() => void attempt(commands.openSongOnYoutube(props.song.id))}
          >
            <Icon name="youtube" class="md" />
            {t("details.open_youtube")}
          </button>
        </Show>
        <button
          type="button"
          class="button"
          data-do="preview"
          disabled={!isAvailable(props.song)}
          title={tip(whyUnavailable(props.song))}
          onClick={() => {
            openDetails(undefined);
            void loadPreview(props.song.id);
          }}
        >
          <Icon name="play" class="md" />
          {t("details.preview")}
        </button>
        <button type="button" class="button" data-do="enqueue" disabled={!isAvailable(props.song)} title={tip(whyUnavailable(props.song))} onClick={() => void enqueue(props.song.id)}>
          <Icon name="queue" class="md" />
          {t("details.add_queue")}
        </button>
        <button
          type="button"
          class="button go"
          data-do="load"
          disabled={!party().stage.canLoad || !isAvailable(props.song)}
          title={tip(whyUnavailable(props.song))}
          onClick={() => {
            openDetails(undefined);
            void load({ Library: props.song.id });
          }}
        >
          <Icon name="playCircle" class="md" />
          {t("details.load_into_game")}
        </button>
      </div>
    </Dialog>
  );
}

/** Only what the song has. */
function Fields(props: { fields: Field[] }) {
  const set = () => props.fields.filter(([, value]) => value !== undefined && value !== null && value !== "");
  return (
    <dl>
      <For each={set()} keyed={false}>
        {(field) => (
          <>
            <dt>{field()[0] === "BPM" || field()[0] === "YouTube" ? field()[0] : t(field()[0] as TextKey)}</dt>
            <dd>{field()[1]}</dd>
          </>
        )}
      </For>
    </dl>
  );
}
