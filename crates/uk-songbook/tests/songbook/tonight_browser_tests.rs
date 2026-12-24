//! Tonight, what was sung, making a song, Settings and the end of the evening in a real browser (`tools/tonight_check.py`).

use uk_songbook::{PhoneSession, PhoneSessionSinger, PhoneSessionSong, PhoneSessionSummary, PhoneSingerScore};

use crate::party::Party;
use crate::sofa_browser_tests::{pictures_of, said_by, tool};

/// `me` sang Waterloo beside the unnamed voice of microphone 3, and the second voice of the duet; Bea a song that has left the
/// library since. The latest is the last.
fn evening(me: &str) -> PhoneSessionSummary {
    let score = |player_id, name: Option<&str>, voice, score| PhoneSingerScore {
        voice,
        player_id,
        name: name.map(str::to_owned),
        share: Some(f64::from(score) / 10000.0),
        score,
    };
    let sung = |at, song_id: &str, title: &str, artist: &str, singers| PhoneSessionSong {
        song_id: song_id.into(),
        title: title.to_owned(),
        artist: artist.to_owned(),
        started_at: format!("2026-12-19T20:{at}:00Z"),
        finished: true,
        counted: true,
        sung_sec: 180.0,
        speed: 1.0,
        singers,
    };
    let best = score(1, Some(me), 0, 8410);
    let singer = |player_id, name: Option<&str>, songs, average| PhoneSessionSinger {
        player_id,
        name: name.map(str::to_owned),
        songs,
        average: Some(average),
        best: Some(average),
    };
    PhoneSessionSummary {
        session: PhoneSession { id: 3, name: None, started_at: "2026-12-19T19:55:00Z".to_owned(), ended_at: None, songs: 3 },
        songs: vec![
            sung("00", "abba", "Waterloo", "ABBA", vec![best.clone(), score(3, None, 0, 4100)]),
            sung("10", "duet", "Nie pytaj nas <b>\"'&", "Łona & Webber", vec![
                score(1, Some("Tomek"), 0, 5000),
                score(2, Some(me), 1, 6200),
            ]),
            sung("20", "gone", "A Song That Is Gone", "Nobody", vec![score(2, Some("Bea"), 0, 7000)]),
        ],
        best: Some(best),
        best_title: Some("Waterloo".to_owned()),
        best_artist: Some("ABBA".to_owned()),
        singers: vec![
            singer(1, Some(me), 2, 0.731),
            singer(2, Some("Bea"), 1, 0.7),
            singer(1, Some("Tomek"), 1, 0.5),
            singer(3, None, 1, 0.41),
        ],
    }
}

async fn check(language: &str, me: &str) {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.simulate_tv, p.rating, p.tonight) = (true, None, Some(evening(me)));
    }
    let mut command = tool("tonight_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(pictures_of(&party));
    if said_by(command).await.is_some() {
        assert!(party.app.party.lock().unwrap().tv_settings, "the settings are open on the TV");
    }
}

#[tokio::test]
async fn tonight_making_and_settings_work_in_a_browser() {
    check("en", "Ania").await;
}

#[tokio::test]
async fn tonight_making_and_settings_work_in_a_browser_in_polish() {
    check("pl", "Ola").await;
}
