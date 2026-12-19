import { services } from './services.ts';
import { createSignal } from 'solid-js';
import type { GameView, VideoView, PhonesView, SongsView, RoomPanels } from '../src/settings-host.ts';

export function fakeRoom(calls: string[], initial: 'en' | 'pl' = 'en'): RoomPanels {
  const say = async (call: string) => { calls.push(call); };
  const [game, updateGame] = createSignal<GameView>({
    players: ['Ania','Michał','Ola','Jan'].map((name,i) => ({ id: i+1, name })),
    newSongsFor: [], lyricsHiding: 'None', speedRound: false, hideNotes: false, hidePoints: false, gridLines: true,
  });
  const play = async (patch: Partial<GameView>) => { updateGame({ ...game(), ...patch }); };
  const [video, updateVideo] = createSignal<VideoView>({ lightTheme: false, reduceEffects: false });
  const [phones, updatePhones] = createSignal<PhonesView['status']>({
    autoStart: true, isRunning: true, pinEnabled: true, pin: '5214', port: 8080, requestsOpen: true, error: null,
  });
  const [full, showCode] = createSignal(false);
  const phone = async (patch: Partial<PhonesView['status']>) => { updatePhones({ ...phones(), ...patch }); };
  let id = 0;
  const folder = (path: string, songs: number) => ({ id: String(++id), path, enabled: true, available: true, songs });
  const [songs, updateSongs] = createSignal<SongsView>({
    sources: [folder('/Music/Karaoke', 596), folder('/Media/USB/UltraStar', 70)], scanning: null,
    columns: ['Artist','Year','Genre','Language','Rating','Media'], showBroken: false, showBlacklisted: false,
  });
  const library = async (patch: Partial<SongsView>) => { updateSongs({ ...songs(), ...patch }); };
  return {
    ...services(calls, initial),
    game: { get view() { return game(); }, host: {
      setLyricsHiding: lyricsHiding => play({ lyricsHiding }), setHideNotes: hideNotes => play({ hideNotes }),
      setHidePoints: hidePoints => play({ hidePoints }), setSpeedRound: speedRound => play({ speedRound }),
      changeSettings: play, setNewSongsFor: newSongsFor => play({ newSongsFor }),
    } },
    video: { get view() { return video(); }, host: {
      async changeSettings(change) { updateVideo({ ...video(), ...change }); },
    } },
    phones: { get view() {
      return { status: phones(), urls: phones().isRunning ? ['http://192.0.2.1:' + phones().port] : [],
        qr: phones().isRunning ? [[true]] : null, isCodeFullScreen: full() };
    }, host: {
      start: () => phone({ isRunning: true }), stop: () => { showCode(false); return phone({ isRunning: false }); },
      setPinEnabled: pinEnabled => phone({ pinEnabled }), setPort: port => phone({ port }),
      regeneratePin: () => phone({ pin: String(1000 + (Number(phones().pin) + 531) % 9000) }),
      setRequestsOpen: requestsOpen => phone({ requestsOpen }), setAutoStart: autoStart => phone({ autoStart }),
      async setCodeFullScreen(on) { showCode(on); await say('setCodeFullScreen ' + on); },
    } },
    songs: { get view() { return songs(); }, host: {
      changeSettings: library,
      addSource: () => library({ sources: [...songs().sources, folder('/Music/' + (id+1), 0)] }),
      removeSource: id => library({ sources: songs().sources.filter(s => s.id !== id) }),
      setSourceEnabled: (id, enabled) => library({ sources: songs().sources.map(s => s.id === id ? { ...s, enabled } : s) }),
      openSourceFolder: id => say('openSourceFolder ' + id), rescanSource: id => say('rescanSource ' + id),
    } },
  };
}
