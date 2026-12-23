//! The library as the interface shows it: one row per song, and for each search the order of the rows and the numbers in
//! the filters. The rows stay in the page; a search sends only their indexes.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use uk_core::history::PlayCounts;
use uk_core::songs::{RatingSummaries, Song, SongFacets, SongIds, SongMarks, SongOrder, SongQuery, SongSort};
use uk_store::documents::LibraryColumn;

use crate::mirrors::SearchScope;

/// A column of the song table, and what the songs can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum Column {
    Title,
    Artist,
    Year,
    Language,
    Genre,
    Tags,
    Edition,
    Creator,
    Bpm,
    Rating,
    Source,
    Media,
    Plays,
    Ratings,
    Liked,
    Accuracy,
}

/// What the library shows and sorts by, of what was sung here.
#[derive(Default)]
pub struct Numbers {
    pub plays: PlayCounts,
    pub ratings: RatingSummaries,
}

impl Column {
    const OPTIONAL: [(Self, LibraryColumn); 15] = [
        (Self::Artist, LibraryColumn::Artist),
        (Self::Year, LibraryColumn::Year),
        (Self::Language, LibraryColumn::Language),
        (Self::Genre, LibraryColumn::Genre),
        (Self::Tags, LibraryColumn::Tags),
        (Self::Edition, LibraryColumn::Edition),
        (Self::Creator, LibraryColumn::Creator),
        (Self::Bpm, LibraryColumn::Bpm),
        (Self::Rating, LibraryColumn::Rating),
        (Self::Source, LibraryColumn::Source),
        (Self::Media, LibraryColumn::Media),
        (Self::Plays, LibraryColumn::Plays),
        (Self::Ratings, LibraryColumn::Ratings),
        (Self::Liked, LibraryColumn::Liked),
        (Self::Accuracy, LibraryColumn::Accuracy),
    ];

    pub fn of(column: LibraryColumn) -> Self {
        Self::OPTIONAL.iter().find(|(_, c)| *c == column).expect("every library column is in the table").0
    }

    /// `None` for the title, which is always shown.
    pub fn optional(self) -> Option<LibraryColumn> {
        Self::OPTIONAL.iter().find(|(c, _)| *c == self).map(|(_, c)| *c)
    }

    fn sort(self) -> SongSort {
        match self {
            Self::Title => SongSort::Title,
            Self::Artist | Self::Media => SongSort::Artist,
            Self::Year => SongSort::Year,
            Self::Language => SongSort::Language,
            Self::Genre => SongSort::Genre,
            Self::Tags => SongSort::Tags,
            Self::Edition => SongSort::Edition,
            Self::Creator => SongSort::Creator,
            Self::Bpm => SongSort::Bpm,
            Self::Rating => SongSort::Rating,
            Self::Source => SongSort::Source,
            Self::Plays => SongSort::Plays,
            Self::Ratings => SongSort::Ratings,
            Self::Liked => SongSort::Liked,
            Self::Accuracy => SongSort::Accuracy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SongRow {
    pub id: String,
    pub source_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    pub language: Option<String>,
    pub genre: Option<String>,
    pub tags: Option<String>,
    pub edition: Option<String>,
    pub creator: Option<String>,
    pub bpm: f64,
    /// 0 to 4 from the views on USDB; none for local songs.
    pub stars: Option<i32>,
    pub is_duet: bool,
    pub is_draft: bool,
    pub has_audio: bool,
    pub has_video: bool,
    pub has_youtube: bool,
    /// The chart's file; none for USDB songs.
    pub chart: Option<String>,
    /// The engine's session that made the song's folder.
    pub creator_session: Option<String>,
}

impl From<&Song> for SongRow {
    fn from(song: &Song) -> Self {
        Self {
            id: song.id.clone(),
            source_id: song.source_id.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            year: song.year,
            language: song.language.clone(),
            genre: song.genre.clone(),
            tags: song.tags.clone(),
            edition: song.edition.clone(),
            creator: song.creator.clone(),
            bpm: song.bpm,
            stars: song.stars(),
            is_duet: song.is_duet,
            is_draft: song.is_draft(),
            has_audio: song.has_local_audio(),
            has_video: song.has_local_video(),
            has_youtube: song.has_youtube(),
            chart: song.txt_path.clone(),
            creator_session: song.creator_session.clone(),
        }
    }
}

/// All songs. `revision` changes with them: an order belongs to the rows of the same revision.
#[derive(Debug, Clone, Serialize, Type)]
pub struct SongRows {
    pub revision: u32,
    pub rows: Vec<SongRow>,
}

/// What the rating filter offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum RatingFilter {
    Favourites,
    Duets,
    Broken,
    Blacklisted,
    Stars1,
    Stars2,
    Stars3,
    Stars4,
}

/// Creator mode's own filter.
#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
pub enum CreatorFilter {
    /// Charts that still have to be checked.
    Drafts,
    /// These songs: the engine's queue knows which.
    Songs(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LibraryQuery {
    pub search: String,
    pub search_in: SearchScope,
    pub rating: Option<RatingFilter>,
    pub language: Option<String>,
    pub genre: Option<String>,
    /// Its first year: 1980.
    pub decade: Option<i32>,
    pub tag: Option<String>,
    pub source_ids: Option<Vec<String>>,
    pub creator: Option<CreatorFilter>,
    pub sort_by: Column,
    pub descending: bool,
}

/// A filter entry and how many songs it would show with everything else that is set.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct Choice<T> {
    pub value: T,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FilterChoices {
    pub ratings: Vec<Choice<RatingFilter>>,
    pub rating_total: u32,
    pub languages: Vec<Choice<String>>,
    pub language_total: u32,
    pub genres: Vec<Choice<String>>,
    pub genre_total: u32,
    /// By their first year, the oldest first.
    pub decades: Vec<Choice<i32>>,
    pub decade_total: u32,
    pub tags: Vec<Choice<String>>,
    pub tag_total: u32,
    /// By source id, only sources with songs to show.
    pub sources: Vec<Choice<String>>,
    pub source_total: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct QueryResult {
    pub revision: u32,
    /// Indexes into [`SongRows::rows`], in the order to show.
    pub order: Vec<u32>,
    /// Songs there would be without search and filters.
    pub total: u32,
    /// How many of them are drafts.
    pub drafts: u32,
    pub filters: FilterChoices,
}

/// The host's marks and what to do with them.
pub struct MarkRules<'a> {
    pub marks: &'a SongMarks,
    pub show_broken: bool,
    pub show_blacklisted: bool,
}

impl MarkRules<'_> {
    fn hidden(&self) -> SongIds {
        match (self.show_broken, self.show_blacklisted) {
            (true, true) => SongIds::default(),
            (true, false) => self.marks.blacklisted_ids().clone(),
            (false, true) => self.marks.broken_ids().clone(),
            (false, false) => Arc::new(self.marks.broken_ids().union(self.marks.blacklisted_ids()).cloned().collect()),
        }
    }
}

/// The songs with their revision, and what is the same for every search in them.
#[derive(Default)]
pub struct LibraryView {
    revision: u32,
    songs: Arc<Vec<Song>>,
    values: Option<Values>,
    order: SongOrder,
}

/// Every language, genre, decade and tag of the songs that are not hidden: an entry stays in its list at zero songs, and in
/// its place. What most songs have comes first, since only the first ones are seen at once.
struct Values {
    hidden: SongIds,
    languages: Vec<String>,
    genres: Vec<String>,
    decades: Vec<i32>,
    tags: Vec<String>,
}

impl LibraryView {
    /// Takes the library's songs; a new revision if they are other ones.
    pub fn update(&mut self, songs: Arc<Vec<Song>>) {
        if !Arc::ptr_eq(&songs, &self.songs) {
            *self = Self { revision: self.revision + 1, songs, ..Self::default() };
        }
    }

    pub fn rows(&self) -> SongRows {
        SongRows { revision: self.revision, rows: self.songs.iter().map(SongRow::from).collect() }
    }

    pub fn query(
        &mut self,
        query: LibraryQuery,
        rules: &MarkRules,
        numbers: Numbers,
        source_label: impl Fn(&str) -> String,
    ) -> QueryResult {
        let hidden = rules.hidden();
        if self.values.as_ref().is_none_or(|v| v.hidden != hidden) {
            self.values = Some(Values::of(&self.songs, hidden.clone()));
        }

        // Songs outside the Creator's filter are left out as hidden ones are: of the list and of every number.
        let left_out = match &query.creator {
            None => hidden.clone(),
            Some(filter) => left_out(&self.songs, filter, &hidden),
        };
        let rating = query.rating;
        let query = SongQuery {
            search: query.search,
            search_in: query.search_in.into(),
            language: query.language,
            genre: query.genre,
            decade: query.decade,
            tag: query.tag,
            source_ids: query.source_ids.map(|ids| ids.into_iter().collect()),
            stars: match rating {
                Some(RatingFilter::Stars1) => Some(1),
                Some(RatingFilter::Stars2) => Some(2),
                Some(RatingFilter::Stars3) => Some(3),
                Some(RatingFilter::Stars4) => Some(4),
                _ => None,
            },
            favourites_only: rating == Some(RatingFilter::Favourites),
            duets_only: rating == Some(RatingFilter::Duets),
            broken_only: rating == Some(RatingFilter::Broken),
            blacklisted_only: rating == Some(RatingFilter::Blacklisted),
            sort_by: query.sort_by.sort(),
            descending: query.descending,
            favourite_ids: rules.marks.favourite_ids().clone(),
            broken_ids: rules.marks.broken_ids().clone(),
            blacklisted_ids: rules.marks.blacklisted_ids().clone(),
            hidden: left_out,
            play_counts: numbers.plays,
            ratings: numbers.ratings,
        };
        // Found songs are references into `songs`: their position is their index.
        let songs = &self.songs;
        let index = |song: &Song| songs.element_offset(song).expect("a song of the library") as u32;
        let order = self.order.apply(&query, songs, source_label).into_iter().map(index).collect();
        let facets = SongFacets::of(&self.songs, &query);
        let shown = || self.songs.iter().filter(|s| hidden.is_empty() || !hidden.contains(&s.id));
        let filters = self.values.as_ref().map(|values| choices(&facets, values, rules)).unwrap_or_default();
        QueryResult {
            revision: self.revision,
            order,
            total: shown().count() as u32,
            drafts: shown().filter(|s| s.is_draft()).count() as u32,
            filters,
        }
    }
}

fn left_out(songs: &[Song], filter: &CreatorFilter, hidden: &SongIds) -> SongIds {
    let wanted: HashSet<&str> = match filter {
        CreatorFilter::Drafts => songs.iter().filter(|s| s.is_draft()).map(|s| s.id.as_str()).collect(),
        CreatorFilter::Songs(ids) => ids.iter().map(String::as_str).collect(),
    };
    let left_out = songs.iter().filter(|s| !wanted.contains(s.id.as_str())).map(|s| s.id.clone());
    Arc::new(left_out.chain(hidden.iter().cloned()).collect())
}

impl Values {
    fn of(songs: &[Song], hidden: SongIds) -> Self {
        let all = SongFacets::of(songs, &SongQuery { hidden: hidden.clone(), ..SongQuery::default() });
        Self {
            languages: all.languages.most_first(),
            genres: all.genres.most_first(),
            decades: all.decades.into_keys().collect(),
            tags: all.tags.most_first(),
            hidden,
        }
    }
}

fn choices(facets: &SongFacets, values: &Values, rules: &MarkRules) -> FilterChoices {
    let counted = |values: &[String], count: &dyn Fn(&str) -> Option<usize>| {
        values.iter().map(|v| Choice { value: v.clone(), count: count(v).unwrap_or(0) as u32 }).collect()
    };
    let stars = |n: i32| facets.stars.get(&n).copied().unwrap_or(0);
    let mut ratings = vec![(RatingFilter::Favourites, facets.favourites), (RatingFilter::Duets, facets.duets)];
    ratings.extend([
        (RatingFilter::Stars1, stars(1)),
        (RatingFilter::Stars2, stars(2)),
        (RatingFilter::Stars3, stars(3)),
        (RatingFilter::Stars4, stars(4)),
    ]);
    if rules.show_broken {
        ratings.push((RatingFilter::Broken, facets.broken));
    }
    if rules.show_blacklisted {
        ratings.push((RatingFilter::Blacklisted, facets.blacklisted));
    }

    FilterChoices {
        ratings: ratings.into_iter().map(|(value, count)| Choice { value, count: count as u32 }).collect(),
        rating_total: facets.stars_total as u32,
        languages: counted(&values.languages, &|v| facets.languages.get(v)),
        language_total: facets.language_total as u32,
        genres: counted(&values.genres, &|v| facets.genres.get(v)),
        genre_total: facets.genre_total as u32,
        decades: values
            .decades
            .iter()
            .map(|d| Choice { value: *d, count: facets.decades.get(d).copied().unwrap_or(0) as u32 })
            .collect(),
        decade_total: facets.decade_total as u32,
        tags: counted(&values.tags, &|v| facets.tags.get(v)),
        tag_total: facets.tag_total as u32,
        sources: facets.sources.iter().map(|(id, n)| Choice { value: id.clone(), count: *n as u32 }).collect(),
        source_total: facets.sources_total as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, artist: &str, title: &str, language: &str) -> Song {
        Song {
            id: format!("a::{id}"),
            source_id: "a".into(),
            artist: artist.into(),
            title: title.into(),
            language: Some(language.into()),
            bpm: 120.0,
            ..Song::default()
        }
    }

    fn library() -> LibraryView {
        let mut duet = song("3", "Céline Dion", "Tell Him", "English, French");
        duet.is_duet = true;
        duet.tags = Some("Draft, Party".into());
        let mut view = LibraryView::default();
        view.update(Arc::new(vec![
            song("1", "Queen", "Bohemian Rhapsody", "English"),
            song("2", "ABBA", "Chiquitita", "Spanish"),
            duet,
        ]));
        view
    }

    fn everything() -> LibraryQuery {
        LibraryQuery {
            search: String::new(),
            search_in: SearchScope::All,
            rating: None,
            language: None,
            genre: None,
            decade: None,
            tag: None,
            source_ids: None,
            creator: None,
            sort_by: Column::Artist,
            descending: false,
        }
    }

    fn ask(view: &mut LibraryView, query: LibraryQuery) -> QueryResult {
        let marks = SongMarks::default();
        view.query(
            query,
            &MarkRules { marks: &marks, show_broken: true, show_blacklisted: true },
            Numbers::default(),
            str::to_owned,
        )
    }

    #[test]
    fn the_order_points_into_the_rows() {
        let mut view = library();
        let rows = view.rows();
        let result = ask(&mut view, everything());
        assert_eq!((result.revision, result.total), (rows.revision, 3));
        let artists: Vec<&str> = result.order.iter().map(|i| rows.rows[*i as usize].artist.as_str()).collect();
        assert_eq!(artists, ["ABBA", "Céline Dion", "Queen"]);

        let found = ask(&mut view, LibraryQuery { search: "dion celine".into(), ..everything() });
        assert_eq!(found.order, [2]);
        let down = ask(&mut view, LibraryQuery { sort_by: Column::Title, descending: true, ..everything() });
        assert_eq!(down.order, [2, 1, 0]);
    }

    #[test]
    fn entries_stay_in_their_list_at_zero() {
        let mut view = library();
        let result = ask(&mut view, LibraryQuery { search: "queen".into(), ..everything() });
        let counts: Vec<(&str, u32)> = result.filters.languages.iter().map(|c| (c.value.as_str(), c.count)).collect();
        assert_eq!(counts, [("English", 1), ("French", 0), ("Spanish", 0)]);
        assert_eq!(result.filters.language_total, 1);
        assert_eq!(result.filters.tags.len(), 2);
    }

    #[test]
    fn what_most_songs_have_is_offered_first_and_nothing_empty() {
        let song = |id: &str, language: &str, year| Song { year, ..song(id, "Band", id, language) };
        let mut view = LibraryView::default();
        view.update(Arc::new(vec![
            song("1", "Danish", Some(2003)),
            song("2", "Polish, Korean", Some(1984)),
            song("3", "polish", Some(1980)),
            song("4", " ", None),
            song("5", "Korean; Polish", Some(1991)),
        ]));
        let query = LibraryQuery { decade: Some(1980), language: Some("Polish".into()), ..everything() };
        let result = ask(&mut view, query);
        assert_eq!(result.order, [1, 2]);
        let counts: Vec<(&str, u32)> = result.filters.languages.iter().map(|c| (c.value.as_str(), c.count)).collect();
        assert_eq!(counts, [("Polish", 2), ("Korean", 1), ("Danish", 0)]);
        let counts: Vec<(i32, u32)> = result.filters.decades.iter().map(|c| (c.value, c.count)).collect();
        assert_eq!(counts, [(1980, 2), (1990, 1), (2000, 0)]);
        assert_eq!(result.filters.decade_total, 3);
    }

    #[test]
    fn duets_by_the_rating_filter() {
        let mut view = library();
        let result = ask(&mut view, LibraryQuery { rating: Some(RatingFilter::Duets), ..everything() });
        assert_eq!(result.order, [2]);
        assert!(result.filters.ratings.contains(&Choice { value: RatingFilter::Duets, count: 1 }));
    }

    #[test]
    fn the_creators_filter_counts_like_the_others() {
        let mut view = library();
        let only = |creator| LibraryQuery { creator: Some(creator), ..everything() };
        let drafts = ask(&mut view, only(CreatorFilter::Drafts));
        assert_eq!((drafts.order, drafts.total, drafts.drafts), (vec![2], 3, 1));
        assert_eq!(drafts.filters.language_total, 1);
        assert_eq!(drafts.filters.languages.len(), 3, "the entries stay");
        let two = ask(&mut view, only(CreatorFilter::Songs(vec!["a::1".into(), "a::2".into(), "gone".into()])));
        assert_eq!(two.order, [1, 0]);
    }

    #[test]
    fn hidden_songs_are_in_no_list_and_no_number() {
        let mut view = library();
        let mut marks = SongMarks::default();
        marks.set(&view.songs[1].clone(), |m| m.blacklisted = true);
        let mut ask = |show_blacklisted| {
            view.query(
                everything(),
                &MarkRules { marks: &marks, show_broken: true, show_blacklisted },
                Numbers::default(),
                str::to_owned,
            )
        };
        let without = ask(false);
        assert_eq!((without.order.len(), without.total), (2, 2));
        assert!(without.filters.languages.iter().all(|c| c.value != "Spanish"));
        assert!(without.filters.ratings.iter().all(|c| c.value != RatingFilter::Blacklisted));
        let with = ask(true);
        assert_eq!((with.order.len(), with.total), (3, 3));
        assert!(with.filters.ratings.contains(&Choice { value: RatingFilter::Blacklisted, count: 1 }));
    }

    #[test]
    fn the_revision_changes_only_with_the_songs() {
        let mut view = library();
        let songs = view.songs.clone();
        let before = view.revision;
        view.update(songs.clone());
        assert_eq!(view.revision, before);
        view.update(Arc::new(songs.to_vec()));
        assert_eq!(view.revision, before + 1);
    }

    #[test]
    fn every_optional_column_has_its_setting() {
        for (column, setting) in Column::OPTIONAL {
            assert_eq!(column.optional(), Some(setting));
            assert_eq!(Column::of(setting), column);
        }
        assert_eq!(Column::Title.optional(), None);
    }

    #[test]
    fn sorts_by_how_often_a_song_was_sung() {
        let mut view = library();
        let marks = SongMarks::new(vec![]);
        let rules = MarkRules { marks: &marks, show_broken: true, show_blacklisted: true };
        let plays = Arc::new([("a::2".to_owned(), 3), ("a::1".to_owned(), 1)].into());
        let query = LibraryQuery { sort_by: Column::Plays, descending: true, ..everything() };
        let answer = view.query(query, &rules, Numbers { plays, ..Numbers::default() }, str::to_owned);
        assert_eq!(answer.order, [1, 0, 2]);
    }
}
