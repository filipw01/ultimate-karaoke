/** The projects of another data folder as the engine lists them (creator/docs/features/session-import.md). */

export type ImportProject = {
  id: string;
  artist: string | null;
  title: string | null;
  state: "generated" | "queued" | "failed" | "unfinished" | "unreadable";
  bytes: number;
  draft: boolean;
  song_folder: string | null;
  song_folder_exists: boolean | null;
  missing: readonly string[];
  already_here: boolean;
};

export type Skipped = { id: string; reason: "not_found" | "already_here" | "unreadable" | "failed"; error?: string };

export type Kind = "done" | "draft" | "unfinished" | "failed" | "unreadable";

/** What was in the queue there and what was left at some step are the same here: both go on in the queue. */
export const kindOf = ({ state, draft }: ImportProject): Kind =>
  state === "generated" ? (draft ? "draft" : "done") : state === "queued" ? "unfinished" : state;

/** Charts that nothing is missing of. Others start work or need somebody: they are chosen by hand. */
export const isChosenFirst = (project: ImportProject) => project.state === "generated" && !project.already_here && project.missing.length === 0 && project.song_folder_exists !== false;

/** It was never saved in the library. */
export const needsFolder = (project: ImportProject) => project.state === "generated" && project.song_folder_exists === null;

/** Its song is not in the library: it has to be written there to be seen. One whose folder is gone gets the same one again. */
export const isNotInLibrary = (project: ImportProject) => project.state === "generated" && project.song_folder_exists !== true;
