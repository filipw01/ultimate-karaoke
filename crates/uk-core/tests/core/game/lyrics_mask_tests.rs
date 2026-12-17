use uk_core::game::LyricsHiding::{self, *};
use uk_core::game::{duet_voices, lyrics_mask};
use uk_core::songs::ultrastar_parser::parse_notes;
use uk_core::songs::{LyricLine, Note, NoteType};

fn line(syllables: &[&str]) -> LyricLine {
    let notes = syllables.iter().zip(0..).map(|(syllable, i)| Note::new(NoteType::Normal, i * 2, 2, 0, *syllable));
    LyricLine::new(0, notes.collect())
}

fn masked(hiding: LyricsHiding, syllables: &[&str]) -> Vec<String> {
    lyrics_mask::apply(&line(syllables), hiding)
}

#[track_caller]
fn assert_shown(syllables: &[&str], rows: &[(LyricsHiding, &str)]) {
    for &(hiding, expected) in rows {
        assert_eq!(expected, masked(hiding, syllables).concat(), "{hiding:?}");
    }
}

#[test]
fn apply_eight_words_each_step_hides_its_words() {
    assert_shown(
        &["I ", "just ", "called ", "to ", "say ", "I ", "love ", "you"],
        &[
            (None, "I just called to say I love you"),
            (LastWord, "I just called to say I love ███"),
            (EveryThirdWord, "I just ██████ to say █ love ███"),
            (EveryOtherWord, "I ████ called ██ say █ love ███"),
            (AllButFirstWord, "I ████ ██████ ██ ███ █ ████ ███"),
            (All, "█ ████ ██████ ██ ███ █ ████ ███"),
        ],
    );
}

#[test]
fn apply_one_word_shows_until_all_is_hidden() {
    assert_shown(
        &["Yeah"],
        &[
            (None, "Yeah"),
            (LastWord, "Yeah"),
            (EveryThirdWord, "Yeah"),
            (EveryOtherWord, "Yeah"),
            (AllButFirstWord, "Yeah"),
            (All, "████"),
        ],
    );
}

#[test]
fn apply_two_words_the_last_is_hidden_from_step_one() {
    assert_shown(
        &["Oh ", "ba", "by"],
        &[
            (None, "Oh baby"),
            (LastWord, "Oh ████"),
            (EveryThirdWord, "Oh ████"),
            (EveryOtherWord, "Oh ████"),
            (AllButFirstWord, "Oh ████"),
            (All, "██ ████"),
        ],
    );
}

#[test]
fn apply_three_words_hides_by_step() {
    assert_shown(
        &["Let ", "it ", "be"],
        &[
            (LastWord, "Let it ██"),
            (EveryThirdWord, "Let it ██"),
            (EveryOtherWord, "Let ██ ██"),
            (AllButFirstWord, "Let ██ ██"),
            (All, "███ ██ ██"),
        ],
    );
}

#[test]
fn apply_four_words_hides_by_step() {
    assert_shown(
        &["We ", "will ", "rock ", "you"],
        &[
            (LastWord, "We will rock ███"),
            (EveryThirdWord, "We will ████ ███"),
            (EveryOtherWord, "We ████ rock ███"),
            (AllButFirstWord, "We ████ ████ ███"),
            (All, "██ ████ ████ ███"),
        ],
    );
}

#[test]
fn apply_word_split_over_syllables_hides_every_part_and_keeps_the_spaces() {
    assert_eq!(
        ["Hel", "lo ", "████", "████ ", "my ", "███ ", "███", "███"],
        masked(EveryOtherWord, &["Hel", "lo ", "dark", "ness ", "my ", "old ", "fri", "end"])[..]
    );
}

#[test]
fn apply_spaces_before_the_words_count_the_same() {
    assert_eq!(["Hel", "lo", " █████"], masked(LastWord, &["Hel", "lo", " world"])[..]);
}

#[test]
fn apply_two_words_in_one_syllable_hides_only_the_hidden_one() {
    assert_eq!(["and █ ", "love ", "███"], masked(EveryOtherWord, &["and I ", "love ", "you"])[..]);
}

#[test]
fn apply_held_note_after_a_space_is_not_the_last_word() {
    assert_eq!(["I ", "love ", "███ ", "█"], masked(LastWord, &["I ", "love ", "you ", "~"])[..]);
}

/// A creator's spaces split "close" into two words; the dash between them is no word of its own.
#[test]
fn apply_dash_between_syllables_goes_with_the_word_before_it() {
    assert_eq!(["You ", "███ ", "█ ", "██"], masked(EveryOtherWord, &["You ", "clo ", "- ", "se"])[..]);
}

#[test]
fn apply_dash_before_the_first_word_goes_with_it() {
    assert_eq!(["- ", "Hey ", "███"], masked(AllButFirstWord, &["- ", "Hey ", "you"])[..]);
    assert_eq!(["█ ", "███ ", "███"], masked(All, &["- ", "Hey ", "you"])[..]);
}

#[test]
fn apply_punctuation_is_part_of_its_word() {
    assert_shown(&["Hello, ", "world!"], &[(LastWord, "Hello, ██████")]);
}

#[test]
fn apply_line_without_words_is_only_hidden_at_the_last_step() {
    assert_shown(&["~", " ~"], &[(AllButFirstWord, "~ ~"), (All, "█ █")]);
}

#[test]
fn apply_duet_each_voice_counts_its_own_lines() {
    let voices = parse_notes(
        "P1\n: 0 2 0 Who \n: 2 2 0 are \n: 4 2 0 you\n- 8\n\
         P2\n: 10 2 0 I \n: 12 2 0 am \n: 14 2 0 the \n: 16 2 0 one\nE",
    );
    let shown = |line: &LyricLine| lyrics_mask::apply(line, LastWord).concat();

    assert_eq!("Who are ███", shown(&voices[0].lines[0]));
    assert_eq!("I am the ███", shown(&voices[1].lines[0]));
    // One singer for both voices: the merged track keeps each voice's lines whole.
    let merged: Vec<String> = duet_voices::merge(&voices).lines.iter().map(shown).collect();
    assert_eq!(["Who are ███", "I am the ███"], merged[..]);
}

#[test]
fn is_word_hidden_no_step_hides_fewer_words_than_the_step_before() {
    for words in 1..=40 {
        let mut before = 0;
        for hiding in LyricsHiding::STEPS {
            let hidden = (0..words).filter(|&i| lyrics_mask::is_word_hidden(hiding, i, words)).count();
            assert!(hidden >= before, "{words} words: {hiding:?} hides {hidden}, the step before {before}");
            before = hidden;
        }
    }
}

#[test]
fn is_word_hidden_steps_one_to_four_hide_the_last_word_and_show_the_first() {
    for hiding in [LastWord, EveryThirdWord, EveryOtherWord, AllButFirstWord] {
        for words in 2..=40 {
            assert!(lyrics_mask::is_word_hidden(hiding, words - 1, words));
            assert!(!lyrics_mask::is_word_hidden(hiding, 0, words));
        }
    }
}

/// Not in C# (there the enum's number is the step).
#[test]
fn steps_are_numbered_from_zero_to_five() {
    for (number, hiding) in (0..).zip(LyricsHiding::STEPS) {
        assert_eq!((number, Some(hiding)), (hiding.step(), LyricsHiding::from_step(number)));
    }
    assert_eq!(Option::None, LyricsHiding::from_step(6));
}
