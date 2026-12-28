//! The sofa page in a real browser on a 360 px screen, in both languages (`tools/sofa_check.py`). Its
//! pictures stay in `$SOFA_PICTURES` if that is set. Without Python or a headless browser it says so and passes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Semaphore;
use uk_core::localization::{Said, SaidArg};
use uk_core::players::{MicCheck, MicNow, NextSinger, Who, plan_mics};

use uk_songbook::{
    ClipInput, PhoneAudio, PhoneSession, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore, PhoneTrack, SongNumbers,
};

use crate::fake_app::{FakeApp, song};
use crate::party::Party;
use crate::sounds::{ffmpeg, tone};

/// The names the script renames itself to last: the TV then hears them in another microphone than planned.
const HEARD_ELSEWHERE: [&str; 2] = ["Ewa", "Iga"];

/// Waterloo by Ewa and the unnamed voice of microphone 1, Africa by Iga and Tomek, the duet by both: the names the script
/// ends with, so that each run finds what it sang.
fn evening() -> PhoneSessionSummary {
    let score = |player_id, name: Option<&str>, score| PhoneSingerScore {
        voice: player_id - 1,
        player_id,
        name: name.map(str::to_owned),
        share: Some(f64::from(score) / 9000.0),
        score,
    };
    let sung = |title: &str, artist: &str, singers| PhoneSessionSong {
        song_id: match title {
            "Waterloo" => "abba",
            "Africa" => "toto",
            _ => "duet",
        }
        .into(),
        title: title.to_owned(),
        artist: artist.to_owned(),
        started_at: "2026-12-19T20:00:00Z".to_owned(),
        finished: true,
        counted: true,
        sung_sec: 180.0,
        speed: 1.0,
        singers,
    };
    PhoneSessionSummary {
        session: PhoneSession { id: 3, name: None, started_at: "2026-12-19T19:55:00Z".to_owned(), ended_at: None, songs: 3 },
        songs: vec![
            sung("Waterloo", "ABBA", vec![score(2, Some("Ewa"), 6400), score(1, None, 3100)]),
            sung("Africa", "Toto", vec![score(1, Some("Iga"), 7200), score(2, Some("Tomek"), 5000)]),
            sung("Nie pytaj nas <b>\"'&", "Łona & Webber", vec![score(1, Some("Ewa"), 4100), score(2, Some("Iga"), 3900)]),
        ],
        best: None,
        best_title: None,
        best_artist: None,
        singers: Vec::new(),
    }
}

/// Stands in for the TV listening before the next song: once one of [`HEARD_ELSEWHERE`] is tonight's singer, plans the
/// next song for them and hears their voice in another microphone.
async fn listen(app: Arc<FakeApp>) {
    let mut done = Vec::new();
    loop {
        {
            let party = &mut *app.party.lock().unwrap();
            let joined: Vec<&str> =
                HEARD_ELSEWHERE.into_iter().filter(|name| !done.contains(name) && party.singers.find(name).is_some()).collect();
            for name in joined {
                let singer = NextSinger { who: Who::Name(name.to_owned()), voice: None };
                let nobody: Vec<_> = party.mics.now.iter().map(|mic| MicNow { holder: None, ..mic.clone() }).collect();
                let mut check = MicCheck::new(plan_mics(&[singer], &nobody));
                let planned = check.plan.takes[0].mic;
                check.voice_in((1..=3).find(|mic| Some(*mic) != planned).unwrap());
                party.mics.next = Some(check);
                done.push(name);
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn the_page_works_in_a_browser_on_a_narrow_screen() {
    let party = Party::started().await;
    let pictures = std::env::var_os("SOFA_PICTURES").map_or_else(|| party.folder.path().join("pictures"), PathBuf::from);
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/sofa_check.py");
    let (url, out) = (party.url(""), pictures.clone());

    {
        let mut p = party.app.party.lock().unwrap();
        p.tonight = Some(evening());
        p.simulate_tv = true;
        p.auto_solos = true;
        // `parts_check.py` rates
        p.rating = None;
    }
    let listening = tokio::spawn(listen(Arc::clone(&party.app)));
    let mut command = Command::new("python3");
    command.arg(script).arg("--strict").arg(url).arg(out);
    let ran = ran_with_browsers(command, 1).await;
    listening.abort();

    let Ok(ran) = ran else {
        eprintln!("not checked in a browser: no python3 here");
        return;
    };
    let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    if ran.status.code() == Some(2) {
        eprintln!("not checked in a browser: {said}");
        return;
    }
    assert!(ran.status.success(), "{said}");
    assert!(pictures.join("2-singers-pl.png").exists());
    for lang in ["en", "pl"] {
        assert!(pictures.join(format!("15-making-{lang}.png")).exists());
    }
    let p = party.app.party.lock().unwrap();
    // English declines the swap and starts the solo from the stage: "Start" loads and starts in one step, so nothing is loaded
    // for it first. Polish confirms, and it starts before the phone even opens Queue. The two duets are loaded by the TV
    // and started from the stage.
    assert_eq!(p.auto_started, 1);
    assert_eq!(p.commands.iter().filter(|cmd| matches!(cmd, uk_songbook::GameCommand::SingNow { .. })).count(), 1);
    assert_eq!(p.commands.iter().filter(|cmd| matches!(cmd, uk_songbook::GameCommand::Play)).count(), 2);
    assert_eq!(p.commands.iter().filter(|cmd| matches!(cmd, uk_songbook::GameCommand::LoadQueued { .. })).count(), 2);
    assert_eq!(p.commands.iter().filter(|cmd| matches!(cmd, uk_songbook::GameCommand::SkipSong)).count(), 4);
}

#[tokio::test]
async fn evening_through_phones_only() {
    for language in ["en", "pl"] {
        let party = Party::started().await;
        {
            let mut p = party.app.party.lock().unwrap();
            p.simulate_tv = true;
            p.start_after_plan = true;
            for (i, name) in ["Blue", "Red", "White", "Gold"].into_iter().enumerate() {
                p.mics.players[i].mic_name = Some(name.to_owned());
                p.mics.now[i].usable = true;
            }
        }
        let url = party.url("");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/evening.py");
        let mut command = Command::new("python3");
        command.arg("-B").arg(script).args(["--strict", "--language", language]).arg(url);
        let ran = ran_with_browsers(command, 1).await.unwrap();
        println!("{}", String::from_utf8_lossy(&ran.stdout));
        assert!(ran.status.success(), "{language}: {}", String::from_utf8_lossy(&ran.stderr));
        let p = party.app.party.lock().unwrap();
        assert_eq!(p.auto_started, 1, "{language}");
        assert_eq!(p.commands.iter().filter(|cmd| matches!(cmd, uk_songbook::GameCommand::Play)).count(), 2, "{language}");
    }
}

#[tokio::test]
async fn live_checks_continue_past_missing_features_without_simulated_voices() {
    for script in ["evening.py", "sofa_check.py"] {
        let mut app = FakeApp::new();
        for (i, song) in app.songs.iter_mut().enumerate() {
            song.id = format!("private / {i}");
            song.title = format!("Local song {i}");
            song.usdb_id = None;
            song.voice1 = None;
            song.voice2 = None;
            if i == 3 {
                song.instrumental_path = Some("backing.ogg".to_owned());
            }
        }
        {
            let p = app.party.get_mut().unwrap();
            p.live_check = true;
            p.simulate_tv = true;
            for (i, mic) in p.mics.players.iter_mut().enumerate() {
                mic.mic_name = Some(format!("Input {i}"));
                p.mics.now[i].usable = true;
            }
        }
        let party = Party::private_session(app).start().await;
        connected_devices(&party);
        let mut command = Command::new("python3");
        command
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tools").join(script))
            .arg(party.url(""))
            .env_remove("SOFA_VOICE_COMMAND");
        if script == "sofa_check.py" {
            command.arg(party.folder.path().join("live"));
        }
        let ran = ran_with_browsers(command, 1).await.unwrap();
        if ran.status.code() == Some(2) && String::from_utf8_lossy(&ran.stderr).contains("no headless browser") {
            continue;
        }
        let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert!(ran.status.success(), "{said}");
        assert!(
            said.contains("making a song: not built in the app yet")
                && said.contains("no SOFA_VOICE_COMMAND")
                && said.contains("Skipped checks:"),
            "{said}"
        );
        if script == "sofa_check.py" {
            assert!(said.contains("Skipped checks: 8"), "{said}");
            assert!(party.folder.path().join("live/10-sound-two-tracks-pl.png").is_file());
            assert!(said.contains("Room: not built in the app yet") && said.contains("pl: phone checks completed"), "{said}");
        }
        assert!(party.app.commands().iter().any(|cmd| matches!(cmd, uk_songbook::GameCommand::Play)));
    }
}

/// Old installations often enabled only slots 1 and 2. Simulate all four devices being connected.
fn connected_devices(party: &Party) {
    use uk_core::settings::SettingsStore;
    use uk_store::documents::{Document, PlayersDocument};
    let players: Vec<_> = (1..=4)
        .map(|id| {
            serde_json::json!({
                "id":id,"active":id<=2,"color":"blue","micName":format!("Input {id}"),
                "mic":{"deviceId":format!("USB {id}"),"channel":"Left"}
            })
        })
        .collect();
    party.settings.save("players", &serde_json::json!({"players":players})).unwrap();
    let saved = PlayersDocument::load(&party.settings);
    assert_eq!(saved.players.iter().filter(|p| !p.active).count(), 2);
    let mut p = party.app.party.lock().unwrap();
    for (slot, player) in p.mics.now.iter_mut().zip(&saved.players) {
        slot.usable = player.mic.is_some();
    }
    p.mics.players = saved.players;
}

#[tokio::test]
async fn four_connected_inputs_are_planned_even_if_two_were_inactive() {
    let party = Party::started().await;
    connected_devices(&party);
    {
        let mut p = party.app.party.lock().unwrap();
        let singers = ["Ann", "Bo", "Jo", "Kay"].map(|name| NextSinger { who: Who::Name(name.into()), voice: None });
        p.mics.next = Some(MicCheck::new(plan_mics(&singers, &p.mics.now)));
    }
    let state = party.json("/api/state").await;
    assert_eq!(state["mics"].as_array().unwrap().iter().filter(|m| m["usable"] == true).count(), 4);
    let takes = state["next"]["takes"].as_array().unwrap();
    assert_eq!(takes.iter().map(|t| t["mic"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 2, 3, 4]);
}

/// `tools/parts_check.py`; `None`: no Python or no browser here.
async fn parts_check(party: &Party, pictures: PathBuf, only_speed: bool) -> Option<String> {
    let mut command = tool("parts_check.py");
    command.arg("--strict").arg(party.url("")).arg(pictures).env_remove("SOFA_SPEED");
    if only_speed {
        command.env("SOFA_SPEED", "1");
    }
    said_by(command).await
}

pub fn tool(name: &str) -> Command {
    let mut command = Command::new("python3");
    command.arg("-B").arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tools").join(name));
    command
}

/// How many browsers may run at a time, however many tests do: more of them slow each other down until a check that
/// measures time says nothing about the page, and all of them together need more memory than a build may have.
const BROWSERS: usize = 6;
static ROOM: Semaphore = Semaphore::const_new(BROWSERS);

/// Waits until there is room for the browsers this script opens, then runs it.
async fn ran_with_browsers(mut command: Command, browsers: u32) -> std::io::Result<Output> {
    let _room = ROOM.acquire_many(browsers).await.unwrap();
    tokio::task::spawn_blocking(move || command.output()).await.unwrap()
}

/// What a script with one browser says; `None`: no Python or no browser here.
pub async fn said_by(command: Command) -> Option<String> {
    said_by_phones(command, 1).await
}

/// The same for a script that opens a browser for each of its phones.
pub async fn said_by_phones(command: Command, phones: u32) -> Option<String> {
    let Ok(ran) = ran_with_browsers(command, phones).await else {
        eprintln!("not checked in a browser: no python3 here");
        return None;
    };
    let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    println!("{said}");
    if ran.status.code() == Some(2) {
        return None;
    }
    assert!(ran.status.success(), "{said}");
    Some(said)
}

/// Two phones: a name moves, a singer is removed, an evening ends before and after a song.
#[tokio::test]
async fn names_belong_to_one_evening_in_a_browser() {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.live_check, p.sung_through, p.rating, p.evening_over) = (true, true, true, None, true);
    }
    let mut command = tool("names_check.py");
    command.arg("--strict").arg(party.url("")).arg(pictures_of(&party));
    said_by_phones(command, 2).await;
}

/// The stage on every page: a song chosen, started, taken back, sung, rated and the next one started without changing a tab, and what
/// must hold in each of its states.
async fn stage_check(language: &str) {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.live_check, p.sung_through, p.rating) = (true, true, true, None);
    }
    let mut command = tool("stage_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

#[tokio::test]
async fn the_stage_is_enough_for_an_evening_in_a_browser() {
    stage_check("en").await;
}

#[tokio::test]
async fn the_stage_is_enough_for_an_evening_in_a_browser_in_polish() {
    stage_check("pl").await;
}

/// Five to eight singers. `added`: the numbers of the microphones after the first four.
async fn eight_check(language: &str, added: &[i32]) {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.live_check, p.sung_through, p.rating) = (true, true, true, None);
        p.add_mics(added);
    }
    let mut command = tool("eight_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

#[tokio::test]
async fn eight_sing_from_their_phones_in_a_browser() {
    eight_check("en", &[5, 6, 7, 8]).await;
}

#[tokio::test]
async fn eight_sing_from_their_phones_in_a_browser_in_polish() {
    eight_check("pl", &[5, 6, 7, 8]).await;
}

#[tokio::test]
async fn the_settings_have_a_place_for_each_of_six_microphones_in_a_browser() {
    let party = Party::started().await;
    party.app.party.lock().unwrap().add_mics(&[6, 8]);
    let mut command = tool("eight_check.py");
    command.args(["--strict", "--settings", "--language", "pl"]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

/// Four microphones: only a duet of both voices changes something.
#[tokio::test]
async fn a_duet_shows_my_place_with_four_microphones_in_a_browser() {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.live_check, p.sung_through, p.rating) = (true, true, true, None);
        // All four are connected
        p.add_mics(&[]);
    }
    let mut command = tool("eight_check.py");
    command.args(["--strict", "--few", "--language", "pl"]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

/// The numbers of the microphones have gaps.
#[tokio::test]
async fn six_sing_from_their_phones_in_a_browser() {
    eight_check("pl", &[6, 8]).await;
}

/// Connections that go silent, end, or stop in the middle of the list.
#[tokio::test]
async fn a_page_copes_with_a_connection_that_goes_silent_in_a_browser() {
    let party = Party::started().await;
    let mut command = tool("stall_check.py");
    command.arg("--strict").arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

/// A TV that takes 13, 20 or 50 s, or never answers: Add, Start, Sing now, the folders and a song being made.
async fn slow_check(language: &str) {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.rating) = (true, None);
    }
    let mut command = tool("slow_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

#[tokio::test]
async fn a_slow_tv_is_not_taken_for_one_that_is_gone_in_a_browser() {
    slow_check("en").await;
}

#[tokio::test]
async fn a_slow_tv_is_not_taken_for_one_that_is_gone_in_a_browser_in_polish() {
    slow_check("pl").await;
}

/// Why a song does not load, on a phone in one language while the TV says it in the other.
async fn reason_check(language: &str, on_the_tv: [&str; 2]) {
    let party = Party::started().await;
    {
        let [video, file] = on_the_tv.map(str::to_owned);
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.rating) = (true, None);
        let name = SaidArg::Text("a.mp3".to_owned());
        let why = [Said::keyed(video, "error.unavailable", vec![]), Said::keyed(file, "check.audio_missing", vec![name])];
        p.cannot_load = Some(why.into());
    }
    let mut command = tool("reason_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

#[tokio::test]
async fn a_phone_says_in_its_own_language_why_a_song_does_not_load_in_a_browser() {
    let polish = ["Ten film nie jest już dostępny na YouTube.", "Nie znaleziono pliku audio: a.mp3"];
    reason_check("en", polish).await;
}

#[tokio::test]
async fn a_phone_says_in_its_own_language_why_a_song_does_not_load_in_a_browser_in_polish() {
    let english = ["This video is no longer available on YouTube.", "Audio file not found: a.mp3"];
    reason_check("pl", english).await;
}

/// The words of the phone's own language stay, and nothing is empty or a key.
#[tokio::test]
async fn a_language_whose_words_do_not_come_leaves_the_page_readable_in_a_browser() {
    let party = Party::started().await;
    let mut command = tool("words_check.py");
    command.arg(party.url(""));
    said_by(command).await;
}

/// Every reason in words, the wait for YouTube, and another try.
#[tokio::test]
async fn a_phone_says_why_a_song_was_not_made_in_a_browser() {
    let party = Party::started().await;
    let mut command = tool("making_check.py");
    command.arg("--strict").arg(party.url("")).arg(pictures_of(&party));
    said_by(command).await;
}

/// Songs with a minute of sound that are sung through; `None`: no ffmpeg here.
async fn with_sound() -> Option<Party> {
    let ffmpeg = ffmpeg()?;
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.live_check, p.sung_through, p.rating) = (true, true, true, None);
        p.numbers.insert("toto".into(), SongNumbers { favourite: true, ..SongNumbers::default() });
        p.numbers_version += 1;
    }
    let sound = party.folder.path().join("song.wav");
    tone(&sound, 440.0, 60);
    *party.app.audio.lock().unwrap() = PhoneAudio::Track(PhoneTrack {
        ffmpeg,
        inputs: vec![ClipInput::File(sound)],
        duration_sec: 60.0,
        tag: "\"song\"".to_owned(),
        direct_type: None,
        on_no_sound: None,
    });
    Some(party)
}

pub fn pictures_of(party: &Party) -> PathBuf {
    let folder = std::env::var_os("SOFA_PICTURES").map_or_else(|| party.folder.path().join("pictures"), PathBuf::from);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[tokio::test]
async fn everything_around_a_song_works_in_a_browser() {
    let Some(party) = with_sound().await else { return };
    parts_check(&party, pictures_of(&party), false).await;
}

/// `tools/own-sound.sh apps/desktop/tools/nested.sh cargo test … listening_works_in_webkit -- --ignored`
#[tokio::test]
#[ignore = "opens a window and plays sound: needs a display and a sound server of its own"]
async fn listening_works_in_webkit() {
    let party = with_sound().await.expect("ffmpeg");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/webkit_listen.py");
    let mut command = Command::new("python3");
    command.arg("-B").arg(script).arg(party.url("")).arg(pictures_of(&party));
    let ran = tokio::task::spawn_blocking(move || command.status()).await.unwrap().unwrap();
    assert!(ran.success());
}

/// Seven hundred songs, all of them sung and rated.
async fn big_library() -> Party {
    let mut app = FakeApp::new();
    app.songs = (0..700).map(|i| song(&format!("id{i}"), &format!("Artist {}", i % 90), &format!("Song {i}"))).collect();
    let numbers = |i: usize| SongNumbers {
        plays: i % 13,
        rated: 1 + i % 4,
        liked: Some(3.25),
        accuracy: Some(4.5),
        favourite: i.is_multiple_of(9),
    };
    app.party.get_mut().unwrap().numbers = (0..700).map(|i| (format!("id{i}"), numbers(i))).collect();
    for (i, song) in app.songs.iter_mut().enumerate() {
        song.year = Some(1950 + i as i32 % 75);
        song.language = Some(format!("Language {}, Language {}", i % 23, i % 7));
        song.genre = Some(format!("Genre {}, Genre {}", i % 60, i % 11));
    }
    // The check wants a solo and a duet
    app.songs[0].is_duet = true;
    Party::private_session(app).start().await
}

/// On a slow phone.
#[tokio::test]
async fn the_page_stays_quick_with_a_big_library() {
    let party = big_library().await;
    let folder = party.folder.path().join("pictures");
    parts_check(&party, folder, true).await;
}

/// Four phones at once on a slow Wi-Fi: the page, the state, the catalog and the numbers, and nothing else.
#[tokio::test]
async fn the_songs_are_there_after_few_and_small_answers() {
    for language in ["en", "pl"] {
        let party = big_library().await;
        let mut command = tool("load_check.py");
        command.arg(party.url("")).args(["--phones", "4", "--list", "--most", "4,70000", "--language", language]);
        println!("{language}:");
        said_by_phones(command, 4).await;
    }
}
