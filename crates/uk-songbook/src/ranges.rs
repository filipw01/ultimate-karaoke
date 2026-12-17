//! Sound as an ordinary file with a length and byte ranges, which phones need to jump in it and to show where it is.

use std::io;
use std::path::Path;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use tokio_util::io::ReaderStream;
use uk_core::songbook::ByteRange;

/// What a phone asks for, and how the answer begins.
pub(crate) struct Asked {
    pub range: ByteRange,
    status: StatusCode,
    headers: HeaderMap,
}

impl Asked {
    /// `Err`: the whole answer, when the file has no such range.
    pub fn new(request: &HeaderMap, length: u64, kind: &'static str, tag: Option<&str>) -> Result<Self, Box<Response>> {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
        // The phone may put ranges together only if they are of one and the same file.
        if let Some(tag) = tag.and_then(|tag| HeaderValue::from_str(tag).ok()) {
            headers.insert(header::ETAG, tag);
        }

        // It has the beginning of a file that is another one by now: it gets the whole.
        let is_same = request.get(header::IF_RANGE).is_none_or(|before| Some(before) == headers.get(header::ETAG));
        let range = request.get(header::RANGE).filter(|_| is_same).and_then(|range| range.to_str().ok());
        let Some(range) = ByteRange::parse(range, length) else {
            headers.insert(header::CONTENT_RANGE, value(format!("bytes */{length}")));
            return Err(Box::new((StatusCode::RANGE_NOT_SATISFIABLE, headers).into_response()));
        };
        headers.insert(header::CONTENT_LENGTH, range.count().into());
        if range.is_partial {
            headers.insert(header::CONTENT_RANGE, value(format!("bytes {}-{}/{length}", range.from, range.end - 1)));
        }
        let status = if range.is_partial { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK };
        Ok(Self { range, status, headers })
    }

    pub fn answer(self, body: Body) -> Response {
        (self.status, self.headers, body).into_response()
    }
}

fn value(text: String) -> HeaderValue {
    HeaderValue::from_str(&text).expect("digits are a header")
}

/// Also for HEAD: the router leaves the body out.
pub(crate) async fn send_file(request: &HeaderMap, path: &Path, kind: &'static str, tag: Option<&str>) -> io::Result<Response> {
    let mut file = tokio::fs::File::open(path).await?;
    let asked = match Asked::new(request, file.metadata().await?.len(), kind, tag) {
        Ok(asked) => asked,
        Err(none) => return Ok(*none),
    };
    file.seek(SeekFrom::Start(asked.range.from)).await?;
    let part = file.take(asked.range.count());
    Ok(asked.answer(Body::from_stream(ReaderStream::new(part))))
}
