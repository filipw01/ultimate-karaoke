use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{PIECE, SongStreams, Stream, StreamReader};
use crate::types::{Cancel, LoadOptions, MediaError};
use crate::youtube::{YouTubeResolver, YtDlpAnswer};
use server::{Answer, Request, StreamServer, now};

#[path = "../../tests/support/stream_server.rs"]
mod server;

const MB: usize = PIECE as usize;

fn bytes(len: usize, seed: usize) -> Vec<u8> {
    (0..len).map(|i| (i.wrapping_mul(31).wrapping_add(seed) >> 3) as u8).collect()
}

fn resolver(server: &StreamServer) -> YouTubeResolver {
    let answer = server.yt_dlp();
    let run = move |arguments: &[String]| Ok(YtDlpAnswer { success: true, stdout: answer(arguments), stderr: String::new() });
    YouTubeResolver::with(Arc::new(run), now)
}

fn open(server: &StreamServer) -> Result<SongStreams, MediaError> {
    let options = LoadOptions { audio: server.has("audio"), ..Default::default() };
    SongStreams::open(&resolver(server), "abc", &options, &Cancel::default())
}

fn reader(stream: &Option<Arc<Stream>>) -> StreamReader {
    let stream = stream.as_ref().expect("the stream is there");
    Stream::find(&stream.address()).expect("mpv finds it").reader()
}

fn read_to_end(reader: &mut StreamReader) -> Result<Vec<u8>, String> {
    let (mut all, mut buffer) = (vec![], vec![0; 100_000]);
    loop {
        match reader.read(&mut buffer, &Cancel::default())? {
            0 => return Ok(all),
            n => all.extend_from_slice(&buffer[..n]),
        }
    }
}

#[test]
fn a_stream_comes_complete_and_in_pieces_with_an_end() {
    let (video, audio) = (bytes(2 * MB + 12_345, 1), bytes(70_000, 2));
    let server = StreamServer::start(&[("video", video.clone()), ("audio", audio.clone())], |_| Answer::Serve);
    let streams = open(&server).unwrap();

    let mut reader_of_video = reader(&streams.video);
    assert_eq!(reader_of_video.size(), video.len() as u64);
    assert!(read_to_end(&mut reader_of_video).unwrap() == video);
    assert!(read_to_end(&mut reader(&streams.audio)).unwrap() == audio);

    let mut asked: Vec<_> = server.requests().into_iter().filter(|r| r.stream == "video").map(|r| (r.from, r.to)).collect();
    asked.sort_unstable();
    assert_eq!(asked, [(0, MB - 1), (MB, 2 * MB - 1), (2 * MB, video.len() - 1)]);
    assert_eq!(server.lookups(), 1);
}

#[test]
fn seeking_goes_on_from_there() {
    let video = bytes(3 * MB, 1);
    let server = StreamServer::start(&[("video", video.clone())], |_| Answer::Serve);
    let streams = open(&server).unwrap();
    let mut reader = reader(&streams.video);
    reader.read(&mut [0; 10], &Cancel::default()).unwrap();

    reader.seek(2_500_000);
    assert!(read_to_end(&mut reader).unwrap() == video[2_500_000..]);
    reader.seek(5);
    assert!(read_to_end(&mut reader).unwrap() == video[5..]);
}

#[test]
fn refused_at_the_start_is_looked_up_again() {
    let video = bytes(1000, 1);
    let rule = |r: &Request| if r.lookup < 3 { Answer::Status(403) } else { Answer::Serve };
    let server = StreamServer::start(&[("video", video.clone()), ("audio", bytes(500, 2))], rule);

    let streams = open(&server).unwrap();

    assert!(read_to_end(&mut reader(&streams.video)).unwrap() == video);
    assert_eq!(server.lookups(), 3);
}

#[test]
fn refused_for_good_fails_after_two_more_lookups() {
    let server = StreamServer::start(&[("video", bytes(1000, 1))], |_| Answer::Status(403));
    let Err(error) = open(&server) else { panic!("it was refused") };
    assert!(error.to_string().contains("HTTP error 403"), "{error}");
    assert_eq!(server.lookups(), 3);
}

#[test]
fn refused_in_mid_song_goes_on_at_the_same_byte_with_a_new_address() {
    let (video, audio) = (bytes(3 * MB, 1), bytes(2 * MB, 2));
    // The first lookup's addresses die after the first piece of each stream.
    let rule = |r: &Request| if r.lookup == 1 && r.from > 0 { Answer::Status(403) } else { Answer::Serve };
    let server = StreamServer::start(&[("video", video.clone()), ("audio", audio.clone())], rule);
    let streams = open(&server).unwrap();

    let (mut of_video, mut of_audio) = (reader(&streams.video), reader(&streams.audio));
    let (got_video, got_audio) = std::thread::scope(|scope| {
        let audio = scope.spawn(|| read_to_end(&mut of_audio));
        (read_to_end(&mut of_video), audio.join().unwrap())
    });

    assert!(got_video.unwrap() == video);
    assert!(got_audio.unwrap() == audio);
    assert_eq!(server.lookups(), 2, "both streams share the new lookup");
    assert_eq!(streams.failure(), None);
}

#[test]
fn a_broken_connection_goes_on_at_the_next_byte_without_a_new_lookup() {
    let video = bytes(MB + 500, 1);
    let rule = |r: &Request| if r.number == 1 { Answer::BreakAfter(200) } else { Answer::Serve };
    let server = StreamServer::start(&[("video", video.clone())], rule);
    let streams = open(&server).unwrap();

    assert!(read_to_end(&mut reader(&streams.video)).unwrap() == video);
    assert_eq!(server.lookups(), 1);
    assert_eq!(server.requests().last().unwrap().from, MB + 200);
}

#[test]
fn a_server_error_is_asked_again_before_the_address_counts_as_refused() {
    let video = bytes(1000, 1);
    let rule = |r: &Request| if r.number < 2 { Answer::Status(503) } else { Answer::Serve };
    let server = StreamServer::start(&[("video", video.clone())], rule);
    let streams = open(&server).unwrap();

    assert!(read_to_end(&mut reader(&streams.video)).unwrap() == video);
    assert_eq!(server.lookups(), 1);
}

#[test]
fn when_one_stream_fails_for_good_the_other_one_ends_too() {
    let rule = |r: &Request| {
        if r.stream == "audio" && r.from > 0 { Answer::Status(403) } else { Answer::Serve }
    };
    let server = StreamServer::start(&[("video", bytes(3 * MB, 1)), ("audio", bytes(2 * MB, 2))], rule);
    let streams = open(&server).unwrap();

    let error = read_to_end(&mut reader(&streams.audio)).unwrap_err();
    assert!(error.contains("HTTP error 403"), "{error}");
    assert!(read_to_end(&mut reader(&streams.video)).is_err());
    assert_eq!(streams.failure(), Some(error));
    assert_eq!(server.lookups(), 3);
}

#[test]
fn stopping_does_not_wait_for_a_dead_connection() {
    let rule = |r: &Request| if r.from > 0 { Answer::Silence } else { Answer::Serve };
    let server = StreamServer::start(&[("video", bytes(2 * MB, 1))], rule);
    let streams = open(&server).unwrap();
    let mut reader = reader(&streams.video);
    reader.seek(PIECE);

    let stop = Cancel::default();
    let start = Instant::now();
    std::thread::scope(|scope| {
        let reading = scope.spawn(|| reader.read(&mut [0; 100], &stop));
        std::thread::sleep(Duration::from_millis(100));
        stop.cancel();
        assert!(reading.join().unwrap().is_err());
    });
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn an_address_is_gone_with_its_song() {
    let server = StreamServer::start(&[("video", bytes(1000, 1))], |_| Answer::Serve);
    let streams = open(&server).unwrap();
    let address = streams.video.as_ref().unwrap().address();
    assert!(Stream::find(&address).is_some());
    drop(streams);
    assert!(Stream::find(&address).is_none());
}

#[test]
fn what_counts_as_a_refusal() {
    // DJ read this out of mpv's log (`StreamRetryTests`); here it is the status itself.
    for (status, refused) in [(403, true), (410, true), (503, true), (502, true), (404, false), (206, false), (429, false)] {
        assert_eq!(super::is_refusal(status), refused, "{status}");
    }
}
