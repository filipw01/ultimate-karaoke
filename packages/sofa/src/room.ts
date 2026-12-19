import { linear } from './slider.ts';

export const PORT = linear({ min: 1024, max: 65535, step: 1, reset: 8080 }, String);
export const WORDS = ['sofa.hide_0', 'sofa.hide_1', 'sofa.hide_2', 'sofa.hide_3', 'sofa.hide_4', 'sofa.hide_5'] as const;
export const ABOUT = ['sofa.hide_0_about', 'sofa.hide_1_about', 'sofa.hide_2_about', 'sofa.hide_3_about', 'sofa.hide_4_about', 'sofa.hide_5_about'] as const;

export function toggle<T>(values: readonly T[], item: T): T[] {
  return values.includes(item) ? values.filter(v => v !== item) : [...values, item];
}

/** No selection means everyone. Ignore players who left. */
export function choose(chosen: readonly number[], active: number[], id: number) {
  const next = toggle(chosen.filter(n => active.includes(n)), id).sort((a,b) => a-b);
  return next.length === active.length ? [] : next;
}
