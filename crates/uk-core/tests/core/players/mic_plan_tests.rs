//! Who takes which microphone before a song (D22, rule 8 of `docs/ui`).

use uk_core::players::{MicNow, MicPlan, MicTake, NextSinger, Who, plan_mics};

pub fn name(name: &str) -> Who {
    Who::Name(name.into())
}

pub fn solo(names: &[&str]) -> Vec<NextSinger> {
    names.iter().map(|n| NextSinger { who: name(n), voice: None }).collect()
}

/// Microphone `mic`, switched on, held by `holder` ("" for nobody), free or last sung since `idle_since`.
pub fn mic(mic: i32, holder: &str, idle_since: u64) -> MicNow {
    MicNow { mic, usable: true, holder: (!holder.is_empty()).then(|| name(holder)), idle_since, phone: false }
}

/// (singer, microphone, from) for each take.
fn takes(plan: &MicPlan) -> Vec<(String, Option<i32>, Option<String>)> {
    let label = |who: &Who| match who {
        Who::Name(name) => name.clone(),
        Who::Voice(slot) => format!("voice {slot}"),
    };
    plan.takes.iter().map(|take| (label(&take.singer.who), take.mic, take.from.as_ref().map(label))).collect()
}

fn t(singer: &str, mic: Option<i32>, from: Option<&str>) -> (String, Option<i32>, Option<String>) {
    (singer.into(), mic, from.map(Into::into))
}

#[test]
fn a_singer_keeps_the_microphone_they_hold() {
    let plan = plan_mics(&solo(&["Anna", "Bob"]), &[mic(1, "Bob", 0), mic(2, "anna", 0)]);

    assert_eq!(vec![t("Anna", Some(2), None), t("Bob", Some(1), None)], takes(&plan));
    assert!(plan.takes.iter().all(|take| take.keeps && !take.heard));
}

#[test]
fn else_the_one_free_the_longest() {
    let plan = plan_mics(&solo(&["Anna", "Bob"]), &[mic(1, "", 9), mic(2, "", 3), mic(3, "", 5)]);

    assert_eq!(vec![t("Anna", Some(2), None), t("Bob", Some(3), None)], takes(&plan));
    assert!(plan.takes.iter().all(|take| !take.keeps));
}

#[test]
fn free_ones_free_equally_long_go_by_number() {
    let plan = plan_mics(&solo(&["Anna"]), &[mic(3, "", 0), mic(2, "", 0)]);

    assert_eq!(vec![t("Anna", Some(2), None)], takes(&plan));
}

#[test]
fn else_one_held_by_somebody_who_does_not_sing_next_who_sang_longest_ago_first() {
    let mics = [mic(1, "Anna", 4), mic(2, "Carl", 7), mic(3, "Dora", 2), mic(4, "Bob", 1)];
    let plan = plan_mics(&solo(&["Anna", "Bob", "Eve"]), &mics);

    assert_eq!(vec![t("Anna", Some(1), None), t("Bob", Some(4), None), t("Eve", Some(3), Some("Dora"))], takes(&plan));
}

#[test]
fn a_free_one_comes_before_a_held_one() {
    let plan = plan_mics(&solo(&["Eve"]), &[mic(1, "Dora", 0), mic(2, "", 8)]);

    assert_eq!(vec![t("Eve", Some(2), None)], takes(&plan));
}

#[test]
fn a_microphone_that_is_off_or_gone_is_not_planned() {
    let off = MicNow { usable: false, ..mic(1, "Anna", 0) };
    let plan = plan_mics(&solo(&["Anna"]), &[off, mic(2, "", 5)]);

    assert_eq!(vec![t("Anna", Some(2), None)], takes(&plan));
}

#[test]
fn more_singers_than_microphones_is_an_answer() {
    let plan = plan_mics(&solo(&["Anna", "Bob", "Carl"]), &[mic(1, "", 0), mic(2, "Bob", 0)]);

    assert_eq!(vec![t("Anna", Some(1), None), t("Bob", Some(2), None), t("Carl", None, None)], takes(&plan));
    let without: Vec<&Who> = plan.without_mic().map(|singer| &singer.who).collect();
    assert_eq!(vec![&name("Carl")], without);
}

#[test]
fn no_microphone_at_all_leaves_everyone_without() {
    let plan = plan_mics(&solo(&["Anna"]), &[]);

    assert_eq!(vec![t("Anna", None, None)], takes(&plan));
    assert!(!plan.all_heard());
}

#[test]
fn an_unnamed_voice_sings_into_its_own_microphone() {
    let singers = [NextSinger { who: Who::Voice(3), voice: Some(1) }, NextSinger { who: name("Anna"), voice: Some(0) }];
    let plan = plan_mics(&singers, &[mic(1, "", 0), mic(3, "", 9)]);

    assert_eq!(vec![t("voice 3", Some(3), None), t("Anna", Some(1), None)], takes(&plan));
    assert_eq!(Some(1), plan.takes[0].singer.voice);
}

#[test]
fn an_unnamed_voice_takes_its_microphone_from_somebody_who_does_not_sing() {
    let plan = plan_mics(&[NextSinger { who: Who::Voice(2), voice: None }], &[mic(1, "", 0), mic(2, "Dora", 0)]);

    assert_eq!(vec![t("voice 2", Some(2), Some("Dora"))], takes(&plan));
    assert!(!plan.takes[0].keeps);
}

#[test]
fn an_unnamed_voice_whose_microphone_is_off_has_none() {
    let off = MicNow { usable: false, ..mic(2, "", 0) };
    let plan = plan_mics(&[NextSinger { who: Who::Voice(2), voice: None }], &[mic(1, "", 0), off]);

    assert_eq!(vec![t("voice 2", None, None)], takes(&plan));
}

#[test]
fn after_the_plan_the_singers_hold_theirs_and_the_others_keep_theirs() {
    let mics = [mic(1, "Dora", 2), mic(2, "Carl", 7), mic(3, "", 0)];
    let plan = plan_mics(&solo(&["Anna", "Bob"]), &mics);

    let holders: Vec<Option<Who>> = plan.holders_after(&mics).into_iter().map(|now| now.holder).collect();
    assert_eq!(vec![Some(name("Bob")), Some(name("Carl")), Some(name("Anna"))], holders);
    assert_eq!(Some(3), plan.mic_of(&name("anna")));
}

#[test]
fn a_take_is_what_the_phones_and_the_tv_show() {
    let plan = plan_mics(&solo(&["Eve"]), &[mic(1, "Dora", 0)]);

    let expected = MicTake {
        singer: NextSinger { who: name("Eve"), voice: None },
        mic: Some(1),
        from: Some(name("Dora")),
        keeps: false,
        heard: false,
    };
    assert_eq!(vec![expected], plan.takes);
}

/// The places on the screen go by the microphones; for up to four it is the order of the singers, as it always was.
#[test]
fn from_five_singers_on_a_plan_is_shown_by_microphone() {
    let names = ["Anna", "Bob", "Cid", "Dana", "Eva", "Fay"];
    let mics = [mic(5, "Anna", 0), mic(3, "Bob", 0), mic(1, "Cid", 0), mic(4, "Dana", 0), mic(2, "Fay", 0)];
    let shown = |names: &[&str]| plan_mics(&solo(names), &mics).as_shown().iter().map(|take| take.mic).collect::<Vec<_>>();

    assert_eq!(vec![Some(5), Some(3), Some(1), Some(4)], shown(&names[..4]));
    assert_eq!(vec![Some(1), Some(2), Some(3), Some(4), Some(5), None], shown(&names), "Eva has none");
}

#[test]
fn a_phone_is_only_its_holders() {
    let phone = |holder| MicNow { phone: true, ..mic(5, holder, 0) };
    // Neither from its holder, who does not sing next, nor from the table
    for holder in ["Dora", ""] {
        let plan = plan_mics(&solo(&["Eve"]), &[phone(holder)]);
        assert_eq!(plan.mic_of(&name("Eve")), None);
    }
    let plan = plan_mics(&solo(&["Eve", "Dora"]), &[mic(1, "", 0), phone("Dora")]);
    assert_eq!((plan.mic_of(&name("Eve")), plan.mic_of(&name("Dora"))), (Some(1), Some(5)));
}
