use uk_core::game::duet_voices::{BOTH_VOICES, DuetChoice, merge, singers};
use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};

/// `players` are set up to sing (mic, on an open display), in player order. Gives (player, voice).
fn sing(tracks: usize, chosen: Option<DuetChoice>, players: &[i32]) -> Vec<(i32, i32)> {
    singers(players, tracks, chosen.as_ref()).iter().map(|s| (s.player_id, s.voice)).collect()
}

#[test]
fn solo_everyone_sings_the_one_voice() {
    assert_eq!(vec![(1, 0), (2, 0), (3, 0)], sing(1, None, &[1, 2, 3]));
}

#[test]
fn duet_only_one_player_sings_both_voices() {
    assert_eq!(vec![(1, BOTH_VOICES)], sing(2, None, &[1]));
}

#[test]
fn duet_two_players_one_voice_each() {
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, None, &[1, 2]));
}

#[test]
fn duet_players_one_and_three_the_second_sings_voice_two() {
    assert_eq!(vec![(1, 0), (3, 1)], sing(2, None, &[1, 3]));
}

#[test]
fn duet_three_or_four_players_the_first_two_sing_the_others_sit_out() {
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, None, &[1, 2, 3]));
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, None, &[1, 2, 3, 4]));
}

/// With more than four nobody is left standing: the voices in turn, as the floor gives them out.
#[test]
fn duet_five_to_eight_players_all_sing_the_voices_in_turn() {
    for count in 5..=8 {
        let players: Vec<i32> = (1..=count).collect();
        let expected: Vec<(i32, i32)> = players.iter().map(|id| (*id, (id - 1) % 2)).collect();
        assert_eq!(expected, sing(2, None, &players));
        // A choice that is no longer possible is no choice.
        assert_eq!(expected, sing(2, Some(DuetChoice::one_each(1, 9)), &players));
    }
}

#[test]
fn duet_eight_players_as_the_host_chose() {
    let choice = DuetChoice { voice1_player_ids: vec![8], voice2_player_ids: (1..=7).collect() };
    let expected: Vec<(i32, i32)> = [(8, 0)].into_iter().chain((1..=7).map(|id| (id, 1))).collect();
    assert_eq!(expected, sing(2, Some(choice), &(1..=8).collect::<Vec<_>>()));
}

#[test]
fn duet_the_hosts_choice_wins() {
    assert_eq!(vec![(4, 0), (2, 1)], sing(2, Some(DuetChoice::one_each(4, 2)), &[1, 2, 3, 4]));
}

#[test]
fn duet_choice_no_longer_possible_falls_back_to_the_first_two() {
    // Player 4 was chosen, but has no mic / display any more.
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, Some(DuetChoice::one_each(4, 2)), &[1, 2, 3]));
    // The same player twice is not a choice.
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, Some(DuetChoice::one_each(2, 2)), &[1, 2]));
}

#[test]
fn nobody_set_up_nobody_sings() {
    assert!(sing(2, None, &[]).is_empty());
}

#[test]
fn duet_the_host_picks_one_singer_they_sing_both_voices() {
    // Several players set up, but the host wants one person to sing the whole duet.
    assert_eq!(vec![(4, BOTH_VOICES)], sing(2, Some(DuetChoice::solo(4)), &[1, 2, 4]));
}

#[test]
fn duet_solo_pick_no_longer_set_up_falls_back_to_the_first_two() {
    assert_eq!(vec![(1, 0), (2, 1)], sing(2, Some(DuetChoice::solo(4)), &[1, 2]));
}

/// Several players may share a voice.
#[test]
fn duet_several_players_share_a_voice() {
    let choice = DuetChoice { voice1_player_ids: vec![3, 1, 3], voice2_player_ids: vec![2] };
    assert_eq!(vec![(3, 0), (1, 0), (2, 1)], sing(2, Some(choice), &[1, 2, 3, 4]));
}

fn line(start: i32, length: i32, text: &str) -> LyricLine {
    LyricLine::new(start, vec![Note::new(NoteType::Normal, start, length, 0, text)])
}

fn syllables(track: &NoteTrack) -> Vec<&str> {
    track.lines.iter().map(|l| l.notes[0].syllable.as_str()).collect()
}

#[test]
fn merge_takes_both_voices_in_time_order() {
    let v1 = NoteTrack::new(0, vec![line(0, 8, "him"), line(100, 8, "him again")]);
    let v2 = NoteTrack::new(1, vec![line(40, 8, "her")]);

    assert_eq!(vec!["him", "her", "him again"], syllables(&merge(&[v1, v2])));
}

#[test]
fn merge_both_sing_at_once_voice_one_counts() {
    // The refrain sung together: one singer cannot sing both lines — they sing voice 1's.
    let v1 = NoteTrack::new(0, vec![line(0, 20, "together (him)")]);
    let v2 = NoteTrack::new(1, vec![line(4, 20, "together (her)"), line(60, 8, "her alone")]);

    assert_eq!(vec!["together (him)", "her alone"], syllables(&merge(&[v1, v2])));
}
