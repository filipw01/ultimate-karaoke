use std::fs;

use tempfile::TempDir;
use uk_youtube::Thumbnails;

use crate::server::Server;

const ID: &str = "dQw4w9WgXcQ";
const PATH: &str = "/vi/dQw4w9WgXcQ/mqdefault.jpg";

#[tokio::test]
async fn a_picture_is_fetched_once_and_then_kept() {
    let (server, cache) = (Server::start().await, TempDir::new().unwrap());
    server.put(PATH, "picture");
    let thumbnails = Thumbnails::at(cache.path().join("thumbs"), &server.url).unwrap();

    let path = thumbnails.get(ID).await.unwrap();
    assert_eq!(cache.path().join("thumbs/dQw4w9WgXcQ.jpg"), path);
    assert_eq!("picture", fs::read_to_string(&path).unwrap());

    server.remove(PATH);
    assert_eq!(Some(path), thumbnails.get(ID).await);
    assert_eq!([PATH], server.paths()[..]);
}

#[tokio::test]
async fn a_picture_that_cannot_be_had_leaves_nothing_and_is_asked_for_again() {
    let (server, cache) = (Server::start().await, TempDir::new().unwrap());
    let thumbnails = Thumbnails::at(cache.path().to_owned(), &server.url).unwrap();

    assert_eq!(None, thumbnails.get(ID).await);
    assert_eq!(0, fs::read_dir(cache.path()).unwrap().count());

    server.put(PATH, "picture");
    assert!(thumbnails.get(ID).await.is_some());
}

#[tokio::test]
async fn without_a_connection_there_is_no_picture() {
    let cache = TempDir::new().unwrap();
    // Port 9 ("discard"): nobody listens there.
    let thumbnails = Thumbnails::at(cache.path().to_owned(), "http://127.0.0.1:9").unwrap();

    assert_eq!(None, thumbnails.get(ID).await);
}

#[tokio::test]
async fn two_who_ask_at_the_same_time_both_get_it() {
    let (server, cache) = (Server::start().await, TempDir::new().unwrap());
    server.put(PATH, "picture");
    let thumbnails = Thumbnails::at(cache.path().to_owned(), &server.url).unwrap();

    let (one, other) = tokio::join!(thumbnails.get(ID), thumbnails.get(ID));

    assert!(one.is_some());
    assert_eq!(one, other);
    assert_eq!(1, fs::read_dir(cache.path()).unwrap().count());
}

#[tokio::test]
async fn only_ids_are_asked_for() {
    let (server, cache) = (Server::start().await, TempDir::new().unwrap());
    let thumbnails = Thumbnails::at(cache.path().to_owned(), &server.url).unwrap();

    for other in ["", "../../x/y/z", "a/b/c/d/e/f", "https://youtu.be/dQw4w9WgXcQ", " dQw4w9WgXcQ"] {
        assert_eq!(None, thumbnails.get(other).await, "{other}");
    }

    assert_eq!(Vec::<String>::new(), server.paths());
}
