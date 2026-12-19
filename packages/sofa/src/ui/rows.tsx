import type { JSX } from '@solidjs/web';
import { createSetting } from './context.tsx';
import { useRun } from '@uk/dj-panels/src/ui/context.ts';
import type { Scale } from '../slider.ts';
import { Toggle, Button } from './parts.tsx';
import { Slider } from './slider.tsx';

export function Row(p: { name: string; hint?: string; children: JSX.Element }) {
  return <div class="uks-setting"><div>{p.name}<small>{p.hint}</small></div><div class="uks-actions">{p.children}</div></div>;
}

export function SwitchRow(p: { name: string; hint?: string; on: boolean; change(on: boolean): Promise<void> }) {
  const run = useRun();
  return <Row name={p.name} hint={p.hint ?? ''}><Toggle name={p.name} on={p.on} change={on => run(() => p.change(on))} /></Row>;
}

export function Range(p: { name: string; scale: Scale; value: number; disabled?: boolean; change(value: number): Promise<void> }) {
  const setting = createSetting(() => p.value, value => p.change(value));
  return <Row name={p.name}><Slider name={p.name} value={setting.value()} scale={p.scale} disabled={!!p.disabled} onInput={setting.set} /></Row>;
}

export function Action(p: { name: string; disabled?: boolean; run(): Promise<unknown> }) {
  const run = useRun();
  return <Button disabled={!!p.disabled} onClick={() => run(() => p.run())}>{p.name}</Button>;
}
