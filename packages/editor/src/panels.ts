/** What is open beside the piano roll: the same for every song. */
export interface Panels {
  /** The song as the TV shows it. */
  readonly preview: boolean;
  readonly inspector: boolean;
}

/** What the inspector shows. */
export type InspectorTab = 'note' | 'song' | 'check';

/** The roll needs the room more than the preview does. */
export const FIRST_PANELS: Panels = { preview: false, inspector: true };

/** Anything unreadable or unknown is as at the first time. */
export function readPanels(json: string | null): Panels {
  try {
    const stored: unknown = JSON.parse(json ?? 'null');
    const { preview, inspector } = (stored && typeof stored === 'object' ? stored : {}) as Partial<Record<keyof Panels, unknown>>;
    return {
      preview: typeof preview === 'boolean' ? preview : FIRST_PANELS.preview,
      inspector: typeof inspector === 'boolean' ? inspector : FIRST_PANELS.inspector,
    };
  } catch {
    return FIRST_PANELS;
  }
}
