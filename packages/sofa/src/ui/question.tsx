import { For, Show, onSettled } from 'solid-js';
import { Icon } from './icon.tsx';
import { moveByArrows } from './arrows.ts';

export interface QuestionProps {
  readonly title: string;
  /** What it is about, where the title does not say it all. */
  readonly about?: string | undefined;
  /** What is lost, and what is kept: a line for each. */
  readonly goes?: string | undefined;
  readonly stays?: string | undefined;
  /** The answer that changes nothing: first, white, in focus; Escape and a press beside the window give it too. */
  readonly no: string;
  readonly yes: string;
  /** Not everything that is asked takes something away: then the second answer is not red. */
  readonly harmless?: boolean;
  readonly close: () => void;
  readonly act: () => void;
}

/** The one pattern for every question on the TV (docs/ui, rule 24). */
export function Question(props: QuestionProps) {
  let dialog!: HTMLDialogElement;
  let no!: HTMLButtonElement;
  onSettled(() => {
    dialog.showModal();
    no.focus();
    return () => dialog.close();
  });
  const lines = () => [['goes', 'bin', props.goes], ['stays', 'check', props.stays]] as const;
  return (
    <dialog
      class="ukp-question" role="alertdialog" aria-label={props.title} ref={el => (dialog = el)}
      onCancel={event => {
        event.preventDefault();
        props.close();
      }}
      onKeyDown={event => {
        moveByArrows(event, dialog);
        // The page behind it has keys of its own
        if (event.key !== 'Escape') event.stopPropagation();
      }}
      onPointerDown={event => event.target === event.currentTarget && props.close()}
    >
      <h2>{props.title}</h2>
      <Show when={props.about}>{about => <p class="ukp-about">{about()}</p>}</Show>
      <For each={lines().filter(line => line[2])} keyed={line => line[0]}>
        {line => <p class={`ukp-${line()[0]}`}><Icon name={line()[1]} /><span>{line()[2]}</span></p>}
      </For>
      <div class="ukp-answers">
        <button type="button" class="ukp-pill ukp-big on" data-do="no" ref={el => (no = el)} onClick={() => props.close()}>{props.no}</button>
        <button
          type="button" class={['ukp-pill ukp-big', { 'ukp-red': !props.harmless }]} data-do="yes"
          onClick={() => {
            const { act } = props;
            props.close();
            act();
          }}
        >
          {props.yes}
        </button>
      </div>
    </dialog>
  );
}
