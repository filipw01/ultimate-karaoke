import { For, Show, createSignal } from 'solid-js';
import { usePage } from '../ui/context.tsx';
import { Icon } from '../ui/icon.tsx';
import type { Named, Person, PlaceHost } from './place-host.ts';
import { parts } from './singers.ts';
import { MOST, singsVoice, swappedVoices, withSinger } from './words.ts';

export function Mark(props: { person: Pick<Person, 'color' | 'mark'> }) {
  return <i class={`ukp-mark uks-badge mark-${props.person.mark ?? 'plain'}`} style={{ '--c': props.person.color ?? '#ffffff80' }} />;
}

export interface SingersChoiceProps {
  readonly host: PlaceHost;
  readonly isDuet: boolean;
  readonly voiceNames?: readonly [string | null | undefined, string | null | undefined] | undefined;
  readonly chosen: readonly Named[];
  readonly choose: (singers: Named[]) => void;
}

/** Who sings: tonight's names as buttons, for a duet once for each voice. Nobody chosen: whoever holds a microphone. */
export function SingersChoice(props: SingersChoiceProps) {
  const { t, failed } = usePage();
  const [adds, setAdds] = createSignal(false);
  const voices = () => (props.isDuet ? ([0, 1] as const) : ([undefined] as const));
  const most = () => props.host.mostSingers?.() ?? MOST;
  const names = () => parts(t, ...(props.voiceNames ?? []));
  const add = async (name: string) => {
    setAdds(false);
    if (!name.trim()) return;
    try {
      const kept = await props.host.addPerson(name.trim());
      if (!singsVoice(props.chosen, { name: kept })) props.choose(withSinger(props.chosen, { name: kept }, props.isDuet ? (props.chosen.some(one => one.voice === 0) ? 1 : 0) : undefined, most()));
    } catch (error) {
      failed(error);
    }
  };
  return (
    <div class="ukp-singers">
      <For each={voices()}>
        {voice => (
          <>
            <Show when={voice !== undefined}>
              <div class="ukp-line">
                <span class="ukp-label">{t('book.voice', voice! + 1)}{props.voiceNames?.[voice!] ? ` · ${names()[voice!]}` : ''}</span>
                <Show when={voice === 1}>
                  <button type="button" class="ukp-pill ukp-quiet ukp-end" data-do="swap" disabled={props.chosen.length < 2} onClick={() => props.choose(swappedVoices(props.chosen))}>
                    <Icon name="swap" />{t('songs.swap')}
                  </button>
                </Show>
              </div>
            </Show>
            <div class="ukp-pills">
              <Show when={voice === undefined}>
                <button type="button" class="ukp-pill" data-do="everyone" aria-pressed={props.chosen.length ? 'false' : 'true'} onClick={() => props.choose([])}>
                  {t('party.everyone')}
                </button>
              </Show>
              <For each={props.host.people()} keyed={one => one.name}>
                {person => (
                  <button
                    type="button" class="ukp-pill" data-person={person().name} aria-pressed={singsVoice(props.chosen, person().who, voice) ? 'true' : 'false'}
                    disabled={props.chosen.length >= most() && !singsVoice(props.chosen, person().who)} onClick={() => props.choose(withSinger(props.chosen, person().who, voice, most()))}
                  >
                    <Mark person={person()} />{person().name}
                  </button>
                )}
              </For>
              <Show when={voice !== 0}>
                <Show
                  when={adds()}
                  fallback={<button type="button" class="ukp-pill ukp-quiet" data-do="someone-else" onClick={() => setAdds(true)}>+ {t('songs.someone_else')}</button>}
                >
                  <input
                    class="ukp-name" data-do="new-name" maxlength={24} aria-label={t('songs.someone_else')} placeholder={t('songs.name')} ref={el => queueMicrotask(() => el.focus())}
                    onKeyDown={event => {
                      if (event.key === 'Enter') void add(event.currentTarget.value);
                      else if (event.key === 'Escape') setAdds(false);
                      else return;
                      event.preventDefault();
                      event.stopPropagation();
                    }}
                    onBlur={() => setAdds(false)}
                  />
                </Show>
              </Show>
            </div>
          </>
        )}
      </For>
      <Show when={props.isDuet && props.chosen.length === 1}>
        <p class="ukp-soft">{t('duet.sings_both', props.host.people().find(one => singsVoice(props.chosen, one.who))?.name ?? '')}</p>
      </Show>
      <Show when={props.isDuet && !props.chosen.length}><p class="ukp-soft">{t('songs.whoever')}</p></Show>
    </div>
  );
}
