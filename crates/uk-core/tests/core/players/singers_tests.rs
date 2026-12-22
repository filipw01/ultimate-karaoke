//! Not from C#: the singers of an evening and the rules for their names (D22).

use uk_core::players::{EveningSinger, EveningSingers, NameRefused, NextSinger, PlayerConfig, Who};

fn mics() -> Vec<PlayerConfig> {
    vec![PlayerConfig { mic_name: Some("Red, taped".into()), ..PlayerConfig::new(1) }, PlayerConfig::new(2)]
}

fn evening(names: &[&str]) -> EveningSingers {
    let mut singers = EveningSingers::default();
    for name in names {
        singers.add(name, None, &mics()).unwrap();
    }
    singers
}

#[test]
fn a_name_is_kept_as_a_player_name_is() {
    let mut singers = EveningSingers::default();

    assert_eq!(Ok("Anna Maria".into()), singers.add("  Anna   Maria ", Some("phone-1"), &mics()));
    assert_eq!(Ok("x".repeat(PlayerConfig::MAX_NAME_LENGTH)), singers.add(&"x".repeat(40), None, &mics()), "as long as today");
    assert_eq!(Err(NameRefused::Empty), singers.add("   ", None, &mics()));
    assert_eq!(2, singers.all().len());
}

#[test]
fn a_singer_remembers_the_phone_that_added_them() {
    let mut singers = EveningSingers::default();
    singers.add("Anna", Some("phone-1"), &mics()).unwrap();
    singers.add("Grandpa", Some("phone-1"), &mics()).unwrap();
    singers.add("Bob", None, &mics()).unwrap();

    let of_phone: Vec<&str> = singers.of_phone("phone-1").map(|singer| singer.name.as_str()).collect();
    assert_eq!(vec!["Anna", "Grandpa"], of_phone);
    assert_eq!(Some(&EveningSinger { name: "Bob".into(), client_id: None, difficulty: None }), singers.find("bob"));
}

#[test]
fn two_singers_may_not_have_the_same_name_in_any_case() {
    let mut singers = evening(&["Anna"]);

    assert_eq!(Err(NameRefused::Taken), singers.add("anna", Some("phone-2"), &mics()));
    assert_eq!(Err(NameRefused::Taken), singers.add(" ANNA ", None, &mics()));
    assert_eq!(1, singers.all().len());
}

#[test]
fn a_microphone_name_belongs_to_that_microphone_unnamed_voice_only() {
    let singers = evening(&[]);

    assert_eq!(Err(NameRefused::MicName), singers.check_name("red, TAPED", &mics(), None, None));
    assert_eq!(Err(NameRefused::MicName), singers.check_name("Microphone 2", &mics(), None, None));
    assert_eq!(Err(NameRefused::MicName), singers.check_name("Red, taped", &mics(), Some(2), None));
    assert_eq!(Ok("Red, taped".into()), singers.check_name("Red, taped", &mics(), Some(1), None));
    assert_eq!(Ok("Microphone 1".into()), singers.check_name("Microphone 1", &mics(), None, None), "mic 1 has a name");
}

#[test]
fn renaming_may_keep_the_own_name_in_another_case_but_not_take_another() {
    let mut singers = evening(&["Anna", "Bob"]);

    assert_eq!(Ok(Some("ANNA".into())), singers.rename("Anna", "ANNA", &mics()));
    assert_eq!(Err(NameRefused::Taken), singers.rename("ANNA", "bob", &mics()));
    assert_eq!(Ok(None), singers.rename("Carl", "Dora", &mics()));
    let names: Vec<&str> = singers.all().iter().map(|singer| singer.name.as_str()).collect();
    assert_eq!(vec!["ANNA", "Bob"], names);
}

#[test]
fn a_removed_singer_frees_the_name() {
    let mut singers = evening(&["Anna", "Bob"]);

    assert!(singers.remove("anna"));
    assert!(!singers.remove("anna"));
    assert_eq!(Ok("Anna".into()), singers.add("Anna", None, &mics()));
}

#[test]
fn a_phone_joins_once_and_a_second_name_renames_it() {
    let mut singers = evening(&["Bob"]);

    assert_eq!(Ok("Anna".into()), singers.join(" Anna ", "phone-1", &mics()));
    assert_eq!(Ok("Ania".into()), singers.join("Ania", "phone-1", &mics()));
    assert_eq!(Err(NameRefused::Taken), singers.join("bob", "phone-1", &mics()));
    assert_eq!(Ok("Ola".into()), singers.join("Ola", "phone-2", &mics()));

    let all: Vec<(&str, Option<&str>)> = singers.all().iter().map(|s| (s.name.as_str(), s.client_id.as_deref())).collect();
    assert_eq!(vec![("Bob", None), ("Ania", Some("phone-1")), ("Ola", Some("phone-2"))], all);
    assert_eq!(Some("Ania"), singers.of_phone_own("phone-1").map(|s| s.name.as_str()));
    assert_eq!(None, singers.of_phone_own("phone-3"));
}

#[test]
fn a_phone_may_keep_its_name_in_another_case() {
    let mut singers = evening(&[]);
    singers.join("anna", "phone-1", &mics()).unwrap();

    assert_eq!(Ok("Anna".into()), singers.join("Anna", "phone-1", &mics()));
    assert_eq!(1, singers.all().len());
}

#[test]
fn old_names_follow_the_default_until_they_choose() {
    use uk_core::game::Difficulty::*;
    let mut names: EveningSingers = serde_json::from_str(r#"[{"name":"Bob"}]"#).unwrap();
    let bob = Who::Name("Bob".into());
    assert_eq!(names.difficulty_of(&bob, Medium), Medium);
    assert!(!names.set_difficulty("Sam", Some(Hard)));
    assert!(names.set_difficulty("bob", Some(Hard)));
    assert_eq!(names.difficulty_of(&bob, Easy), Hard);
    assert_eq!(names.difficulty_of(&Who::Voice(1), Easy), Easy);
    assert!(names.set_difficulty("Bob", None));
    assert_eq!(names.difficulty_of(&bob, Easy), Easy);
}

fn sung(name: &str, voice: Option<usize>) -> NextSinger {
    NextSinger { who: Who::Name(name.into()), voice }
}

#[test]
fn solo_after_solo_and_duet_after_solo_keep_the_first_singer() {
    let mut names = evening(&["Ania", "Ben"]);
    assert!(names.default_singers(1).is_empty());
    names.remember_sung(&[sung("Ben", None)]);
    assert_eq!(names.default_singers(1), [sung("Ben", None)]);
    assert_eq!(names.default_singers(2), [sung("Ben", Some(0))]);
}

#[test]
fn duet_after_duet_keeps_voice_and_order_across_name_changes() {
    let mut names = evening(&["Ania", "Ben"]);
    let duet = [sung("Ben", Some(1)), sung("Ania", Some(0))];
    names.remember_sung(&duet);
    assert_eq!(names.default_singers(2), duet);
    names.rename("BEN", "Ola", &[]).unwrap();
    assert_eq!(names.default_singers(2)[0], sung("Ola", Some(1)));
    names.remove("ola");
    assert_eq!(names.default_singers(1), [sung("Ania", None)]);
}

#[test]
fn solo_after_four_keeps_all_four_in_singing_order() {
    let mut names = evening(&["Ania", "Ben", "Ola", "Jan"]);
    names.remember_sung(&["Jan", "Ola", "Ben", "Ania"].map(|name| sung(name, None)));
    assert_eq!(names.default_singers(1), ["Jan", "Ola", "Ben", "Ania"].map(|name| sung(name, None)));
    assert_eq!(
        names.default_singers(2),
        [sung("Jan", Some(0)), sung("Ola", Some(1)), sung("Ben", Some(0)), sung("Ania", Some(1))]
    );
}

#[test]
fn a_claimed_name_moves_to_the_phone_with_its_difficulty() {
    let mut names = EveningSingers::default();
    names.join("Ania", "old", &[]).unwrap();
    names.join("Ben", "new", &[]).unwrap();
    names.set_difficulty("Ania", Some(uk_core::game::Difficulty::Hard));

    assert_eq!(names.claim("ANIA", "new").as_deref(), Some("Ania"));

    assert_eq!(names.of_phone_own("old"), None, "it is asked who it is");
    assert_eq!(names.of_phone_own("new").unwrap().difficulty, Some(uk_core::game::Difficulty::Hard));
    assert_eq!(names.of_phone("new").count(), 1, "a phone is one singer");
    assert_eq!(names.find("Ben").unwrap().client_id, None, "Ben stays, without a phone");
    assert_eq!(names.claim("Ola", "new"), None);
    assert_eq!(names.of_phone_own("new").unwrap().name, "Ania");
}

#[test]
fn an_evening_is_empty_only_without_names_and_without_a_line_up() {
    let mut names = EveningSingers::default();
    assert!(names.is_empty());
    names.remember_sung(&[NextSinger { who: Who::Voice(1), voice: None }]);
    assert!(!names.is_empty());
    assert!(!evening(&["Ania"]).is_empty());
}
