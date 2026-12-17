import { Show, createEffect } from 'solid-js';
import { say } from '../texts.ts';
import { useEditor } from './context.ts';

const SHOWN_MS = 6000;

/** What the last command had to say. Also in an open window, because nothing outside it can be seen above it. */
export function Toast() {
  const { session, state, t } = useEditor();
  createEffect(() => state().toast?.id, id => {
    if (id === undefined) return;
    const timer = setTimeout(() => session.dismissToast(id), SHOWN_MS);
    return () => clearTimeout(timer);
  });
  return (
    <Show when={state().toast}>
      {toast => (
        <div class="toast uke-toast" role="status" onClick={() => session.dismissToast(toast().id)}>
          <div>{say(t, toast().message)}</div>
        </div>
      )}
    </Show>
  );
}
