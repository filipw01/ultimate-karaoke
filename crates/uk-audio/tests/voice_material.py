"""Material for the voice tests (`voice_tests`, `device_tests::on_own_sound_two_microphones_…`): raw f32 LE mono 48 kHz files
in local/audio/voice, or the folder given as the first argument (never committed). Needs numpy, ffmpeg, espeak-ng, flite and
the owner's songs (read only), whose folder is in SONGS:
    SONGS=… local/snapshot/.venv/bin/python -I crates/uk-audio/tests/voice_material.py
Close-talk sounds are scaled to an active level of -20 dBFS: normal speech into a handheld microphone at a singing gain.
The table microphone, one metre from the talker, is simulated: the direct sound 26 dB lower (inverse square law, 5 cm
against 1 m) plus a living room's diffuse reverberation (RT60 0.5 s) of the same energy as the direct sound (critical
distance about 0.6-0.9 m for 60 m3)."""
import os, subprocess, sys, numpy as np
R = 48000
here = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../local/audio/voice")
os.makedirs(here, exist_ok=True)
songs = os.environ["SONGS"]
rng = np.random.default_rng(7)

def decode(args):
    out = subprocess.run(["ffmpeg", "-v", "error", *args, "-ac", "1", "-ar", str(R), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(out, dtype="<f4").astype(np.float64)

def tts(cmd, text):
    tmp = os.path.join(here, "tmp.wav")
    subprocess.run(cmd(tmp, text), check=True, capture_output=True)
    x = decode(["-i", tmp]); os.remove(tmp); return x

def db(x): return 20 * np.log10(max(x, 1e-12))
def active_rms(x):
    b = x[: len(x) // 480 * 480].reshape(-1, 480); r = np.sqrt((b ** 2).mean(1))
    return np.sqrt((r[r > r.max() * 0.03] ** 2).mean())
def at_level(x, dbfs): return x * (10 ** (dbfs / 20) / active_rms(x))
def silence(s): return np.zeros(int(s * R))
def pink(n):
    w = rng.standard_normal(n); f = np.fft.rfft(w); k = np.arange(len(f)); k[0] = 1
    p = np.fft.irfft(f / np.sqrt(k), n); return p / np.sqrt((p ** 2).mean())
def save(name, x):
    x.astype("<f4").tofile(os.path.join(here, name + ".f32")); print(f"{name:14} {len(x)/R:5.1f} s  active {db(active_rms(x)):6.1f} dBFS  peak {db(np.abs(x).max()):6.1f} dBFS")

espeak = lambda voice: (lambda out, text: ["espeak-ng", "-v", voice, "-s", "155", "-w", out, text])
flite = lambda out, text: ["flite", "-t", text, "-o", out]
speech_pl = tts(espeak("pl"), "Cześć, to ja, Ania. Mam ten czerwony mikrofon. Słychać mnie? Raz, dwa, trzy, próba mikrofonu.")
speech_en = tts(espeak("en-gb"), "Hello, it's me. I have the blue microphone now. Can you hear me? One, two, three.")
speech_flite = tts(flite, "Okay, my turn. Give me the microphone with the stripes, please. Testing, testing.")
hej = tts(espeak("pl"), "Hej!")
voc = decode(["-ss", "40", "-t", "15", "-i", f"{songs}/ABBA - Chiquitita/ABBA - Chiquitita [VOC].mp3"])
instr = decode(["-ss", "40", "-t", "15", "-i", f"{songs}/ABBA - Chiquitita/ABBA - Chiquitita [INSTR].mp3"])

def cough():
    # Three phases (explosive, intermediate, sometimes voiced): broadband noise, 0.35 s, the last 60 ms a weak buzz.
    n = int(0.35 * R); t = np.arange(n) / R
    env = np.minimum(t / 0.008, 1) * np.exp(-t / 0.09)
    noise = np.convolve(rng.standard_normal(n), np.ones(6) / 6, "same")
    buzz_t = t[t > 0.25] - 0.25
    buzz = np.zeros(n); buzz[t > 0.25] = 0.15 * np.sign(np.sin(2 * np.pi * 140 * buzz_t)) * np.exp(-buzz_t / 0.04)
    return noise * env + buzz
def bump():
    # A microphone knocked or put down: a click and a low thump ringing out in 80 ms, peaks near full scale.
    n = int(0.12 * R); t = np.arange(n) / R
    return 0.9 * np.sin(2 * np.pi * 90 * t) * np.exp(-t / 0.025) + 0.6 * rng.standard_normal(n) * np.exp(-t / 0.002)
def room(x):
    n = int(0.6 * R); t = np.arange(n) / R
    tail = rng.standard_normal(n) * np.exp(-6.91 * t / 0.5); tail[: int(0.005 * R)] = 0
    tail *= 1 / np.sqrt((tail ** 2).sum())
    direct = x * 10 ** (-26 / 20)
    m = len(direct) + len(tail); size = 1 << (m - 1).bit_length()
    wet = np.fft.irfft(np.fft.rfft(direct, size) * np.fft.rfft(tail, size), size)[: len(x)]
    return direct + wet

# The TV between songs, as a microphone lying beside it hears it: a song's full mix (with its singer) through the room.
gimme = decode(["-ss", "95", "-t", "23", "-i", f"{songs}/ABBA - Gimme Gimme Gimme/ABBA - Gimme Gimme Gimme.mp3"])
fernando = decode(["-t", "14", "-i", f"{songs}/ABBA - Fernando/ABBA - Fernando.mp3"])
def tv(x, dbfs):
    wet = room(x)
    return at_level(wet, dbfs) + 10 ** (-60 / 20) * pink(len(x))

coughs = np.concatenate([silence(0.5), at_level(cough(), -14), silence(0.25), at_level(cough(), -16), silence(1.0)])
save("speech_pl", np.concatenate([silence(0.5), at_level(speech_pl, -20), silence(1.0)]))
save("speech_en", np.concatenate([silence(0.5), at_level(speech_en, -20), silence(1.0)]))
save("speech_flite", np.concatenate([silence(0.5), at_level(speech_flite, -20), silence(1.0)]))
save("singing", np.concatenate([silence(0.5), at_level(voc, -18), silence(1.0)]))
save("hej", np.concatenate([silence(0.5), at_level(hej, -20), silence(1.5)]))
save("cough", coughs)
save("bump", np.concatenate([silence(0.5), bump(), silence(0.6), bump(), silence(1.0)]))
save("room", 10 ** (-60 / 20) * pink(8 * R))
save("room_tv", 10 ** (-60 / 20) * pink(15 * R) + room(at_level(instr, -14)))
# A chorus that comes in: Gimme! Gimme! Gimme! is 10.7 dB louder from 107 s on, here at 12 s.
save("tv_chorus", tv(gimme, -38))
# The next song starts out of near silence (Fernando's beginning), after three seconds of a quiet room.
save("tv_start", np.concatenate([10 ** (-60 / 20) * pink(3 * R), tv(fernando, -38)]))
# Somebody picks up the microphone that lay beside the TV and talks; the TV plays on. Once at a quiet TV, once at a loud one.
for name, dbfs in [("pickup_quiet_tv", -42), ("pickup_loud_tv", -30)]:
    music = tv(gimme[: 15 * R], dbfs)
    talk = np.concatenate([silence(6.0), at_level(speech_pl, -20)])
    music[: len(talk)] += talk[: len(music)]
    save(name, music)
for name in ["speech_pl", "speech_en", "speech_flite", "singing", "cough"]:
    x = np.fromfile(os.path.join(here, name + ".f32"), dtype="<f4").astype(np.float64)
    save(name + "_table", room(x) + 10 ** (-60 / 20) * pink(len(x)))
