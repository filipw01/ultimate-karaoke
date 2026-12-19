import { createSignal } from 'solid-js';
import { languageChoices } from '../../editor/src/languages.ts';
import { GROUPS } from '../src/shortcuts.ts';
import type { LanguageCode, MakingView, OnlineView, RoomPanels } from '../src/settings-host.ts';

/** Pretend responses only. No account secrets enter the view or the calls log. */
export function services(calls: string[], initial: LanguageCode): Pick<RoomPanels, 'making' | 'online' | 'log' | 'language' | 'shortcuts'> {
  const say = async (call: string) => { calls.push(call); };
  const [language, choose] = createSignal(initial);
  const [tooltips, tips] = createSignal(true);
  const [restart, requireRestart] = createSignal(false);
  const [making, make] = createSignal<Omit<MakingView, 'languages'>>({
    folder: '/Music/Karaoke', running: true, paused: false, language: initial, videoHeight: 720, audioFormat: 'mp3',
    auto: true, everyMin: 10, micGain: 1, micId: null, microphones: [{ value: 'usb', label: 'USB' }],
    tolerance: 3, pitchLine: false, hidden: ['fix','notes'],
  });
  const patch = async (change: Partial<MakingView>) => { make({ ...making(), ...change }); };
  const [online, update] = createSignal<OnlineView>({
    accounts: { app: 'ania', engine: null }, enabled: true, syncing: false, mode: 'Favourites',
    paused: false, folder: '/Music/USDB', progress: '46 / 100', version: '2026.11.01', updateTo: '2026.12.01', updating: false,
  });
  const change = async (patch: Partial<OnlineView>) => { update({ ...online(), ...patch }); };
  return {
    shortcuts: { groups: GROUPS },
    language: { get view() { return { language: language(), tooltips: tooltips() }; }, host: {
      async chooseLanguage(code) { choose(code); }, async changeSettings(change) { tips(change.tooltips); },
    } },
    log: { get view() { return { crashes: 2, canTakeOver: true, restartNeeded: restart() }; }, host: {
      openTodaysLog: () => say('openTodaysLog'), openLogFolder: () => say('openLogFolder'), openDataFolder: () => say('openDataFolder'),
      openCrashReports: () => say('openCrashReports'), openEngineLog: () => say('openEngineLog'), backUp: () => say('backUp'),
      async restore() { requireRestart(true); await say('restore'); },
      async takeOverUltrastarDj() { requireRestart(true); await say('takeOverUltrastarDj'); },
      importProjects: () => say('importProjects'), quit: () => say('quit'),
    } },
    making: { get view() {
      return { ...making(), languages: languageChoices(language()).map(({ code, name }) => ({ value: code, label: name })) };
    }, host: {
      changeSettings: patch, chooseFolder: () => patch({ folder: '/Music/New' }),
      setRunning: running => patch({ running }), setPaused: paused => patch({ paused }),
      openModelDownloads: () => say('openModelDownloads'), openStorage: () => say('openStorage'),
    } },
    online: { get view() { return online(); }, host: {
      login: (account, name) => change({ accounts: { ...online().accounts, [account]: name } }),
      logout: account => change({ accounts: { ...online().accounts, [account]: null } }),
      useAppLogin: () => change({ accounts: { ...online().accounts, engine: online().accounts.app } }),
      setEnabled: enabled => change({ enabled }), syncUsdb: async full => { await say('syncUsdb ' + full); await change({ syncing: true }); },
      stopSync: () => change({ syncing: false }), setTextsMode: mode => change({ mode }), setPaused: paused => change({ paused }),
      chooseTextsFolder: () => change({ folder: '/Music/Texts' }), resetTextsFolder: () => change({ folder: null }),
      showTextsFolder: () => say('showTextsFolder'), updateYtDlp: () => change({ version: online().updateTo ?? online().version, updateTo: null }),
    } },
  };
}
