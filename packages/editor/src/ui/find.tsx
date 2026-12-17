import { createEffect, createMemo } from 'solid-js';
import { useEditor } from './context.ts';
import { Icon } from './icon.tsx';

/** Finds a syllable. The matches are marked on the piano roll. */
export function Find() {
  const { session, state, t } = useEditor();
  let field!: HTMLInputElement;
  const count = createMemo(() => (state().editor, state().find, session.matches().length));
  createEffect(() => state().find?.asked, () => {
    field.focus();
    field.select();
  });
  const find = () => state().find!;
  return (
    <div class="uke-find" role="search">
      <input
        ref={el => (field = el)}
        class="text"
        type="text"
        data-keys="find"
        placeholder={t('editor.find')}
        aria-label={t('editor.find')}
        value={state().find?.query ?? ''}
        onInput={event => session.setQuery(event.currentTarget.value)}
      />
      <span class="small muted uke-count">
        {!state().find?.query.trim() ? '' : count() ? `${Math.min(find().index, count() - 1) + 1}/${count()}` : t('editor.find_none')}
      </span>
      <button type="button" class="icon-button" title={t('editor.find_previous')} aria-label={t('editor.find_previous')} onClick={() => session.goToMatch(-1)}>
        <Icon name="up" class="md" />
      </button>
      <button type="button" class="icon-button" title={t('editor.find_next')} aria-label={t('editor.find_next')} onClick={() => session.goToMatch(1)}>
        <Icon name="down" class="md" />
      </button>
      <button type="button" class="icon-button" title={t('editor.close')} aria-label={t('editor.close')} onClick={() => session.closeFind()}>
        <Icon name="close" class="md" />
      </button>
    </div>
  );
}
