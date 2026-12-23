//! The song model and everything that reads, checks, finds and marks songs.

pub mod chart_text;
mod load_failure;
mod repository;
mod song;
mod song_check;
mod song_facets;
mod song_marks;
mod song_picture;
mod song_query;
mod song_ratings;
mod song_search;
mod song_summary;
mod song_validator;
pub mod source_availability;
pub mod ultrastar_parser;
mod usdb;
pub mod usdb_text_files;
pub mod value_list;
pub mod youtube_id;

pub use load_failure::LoadFailure;
pub use repository::{LoadFailureStore, SongRepository, SongSource, SongSourceType, StoreError};
pub use song::{LyricLine, Note, NoteTrack, NoteType, Song};
pub use song_check::problems;
pub use song_facets::{CountsByText, SongFacets};
pub(crate) use song_marks::{SongKey, song_key, source_of};
pub use song_marks::{SongMark, SongMarks};
pub use song_picture::SongPicture;
pub use song_query::{SongIds, SongOrder, SongQuery, SongSort};
pub use song_ratings::{
    MAX_STARS, MIN_STARS, RatingSummaries, RatingSummary, RatingsMove, SongRating, SongRatingStore, SongRatings,
};
pub use song_search::{Hit, SearchKeyCache, SearchScope, SongSearch, allowed_typos, distance, fold};
pub use song_summary::{SongSummary, note_name};
pub use song_validator::{FileExistence, SongValidation, SongValidationError, validate};
pub use usdb::{UsdbCatalog, UsdbCatalogEntry, UsdbClient, UsdbError, UsdbSyncProgress, UsdbWatermark};
pub use usdb_text_files::UsdbTextsMode;
