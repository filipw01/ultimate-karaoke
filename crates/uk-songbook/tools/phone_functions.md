# What the phone page can do, and what tests it

Every entry of an inventory of the page as it was before the new look, where it is now, and the check that does it in a browser
(`tools/*.py`, started by `tests/songbook/*_browser_tests.rs`) or against the server (`tests/songbook/`). "Agreed": taken away on
purpose. Whoever moves or drops something changes its row.

## A. Opening, connection, storage

| # | What | Where it is now | Test |
|---|---|---|---|
| A1 | Title, icons, dark theme colour, safe areas, at most 520 px wide | the same, in `head.html` and `look.css` | icons: `server_tests` the_page_names_its_icons_and_both_are_there. No browser test for the safe areas: the headless browser has no notch; read in the style sheet |
| A2 | Words in the phone's language come with the page; the songs are asked for ahead of the state | the same | `server_tests` the_page_brings_the_search_the_words_and_the_version_of_the_catalog, `load_check.py` |
| A3 | A page kept from before works on; the catalog is kept by its version | the same | `server_tests` a_phone_that_has_the_page_is_told_only_that, `load_check.py` ("second"), `stall_check.py` run ("kept") |
| A4 | A read without an answer is asked again, and a line says so | the line at the top of the page | `stall_check.py` load, also with a browser that ends the given-up request late |
| A5 | A slow answer that keeps coming is not cut off | the same | `stall_check.py` run covers one that stops in the middle. No browser test for one that is only slow: seen on the slow line of `load_check.py` |
| A6 | A change is sent once, never again by itself | the same; new: without an answer it is given up after 10 s, the buttons are free, and the state is asked for: it tells whether the TV is gone, whether the change was made after all (a song in the queue, a star, a setting), or that nobody knows. While the TV loads a song, reads folders or stops a song being made, the page says so and waits up to a minute | `slow_check.py`, `stall_check.py` once and given_up, `people_check.py` offline and silences |
| A7 | "The TV does not answer" | the message above the stage; in an open sheet, at the button that was pressed | `stage_check.py` refused and not_added, `people_check.py` offline, `tonight_check.py` refused |
| A8 | Goes on with what it knows, recovers by itself | the same | `stall_check.py` pocket and load |
| A9 | State every 3 s, the open page every 2 s, never two questions at once | the same; the stage asks on every page | no browser test for the pace: read in `base.js` and `start.js`; the refresh itself is met in every check |
| A10 | The app's log hears how the opening went | the same | `stall_check.py` told and left |
| A11 | Kept on the phone: id, language, last name, closed rating | the same names of the keys | `stage_check.py` rating, `people_check.py` join and pin |
| A12 | Kept until the tab closes: PIN, page, song being made | the same names of the keys | `people_check.py` pin and old_tab, `tonight_check.py` make |
| A13 | Not kept over a refresh: search, filters, order | the same | no browser test: nothing writes them; read in the source |
| A14 | Blocked storage stopped the old page | changed: the page goes on without it | `stage_check.py` blocked, `people_check.py` blocked_storage |
| A15 | A message on top, the newest replaces the last | above the stage, at the top while something is open; never over a button of what is open; read out; a long one stays longer | `stage_check.py` covers_nothing, `slow_check.py` long_enough |
| A16 | Words missing: the page's English stays | the same | no browser test: read in `loadTexts` |

## B. PIN

| # | What | Where it is now | Test |
|---|---|---|---|
| B1 | PIN page: title, "It is on the TV, under the code.", number keyboard, at most 8, Enter or Open sends | PIN page; no tabs, no stage | `people_check.py` pin; number keyboard and length: no browser test: attributes of the field; read in `people.html` |
| B2 | "Wrong PIN", only if one was sent | under the PIN field; also "The TV does not answer" there (new) | `people_check.py` pin |
| B3 | "Too many wrong PINs. Try again in 0:30": counts down, Open disabled meanwhile | under the PIN field | `people_check.py` pin_wait |
| B4 | PIN switched on or changed in the evening: every phone falls to the PIN page, sheets close, sound stops | PIN page | `people_check.py` pin_wait (page, sheets, tabs and stage); sound: no browser test there: nothing plays in this check; read in the code |
| B5 | Language can be changed on the PIN page | button at the top right of the PIN and the join page | `people_check.py` pin |

## C. Joining and the own name

| # | What | Where it is now | Test |
|---|---|---|---|
| C1 | "Who is singing?", name field, Come in, Enter joins | join page. "You are on the living-room TV" is the small line over the title. Changed: the field takes 24 characters, the server's limit, instead of 40 | `people_check.py` join; nickname autofill: no browser test: an attribute; read in `people.html` |
| C2 | Name field filled with the last name of this phone | join page | `names_check.py` claim, end_unsung; `people_check.py` names |
| C3 | Hint: no account needed, singing works without a phone | join page, under the title | no browser test: fixed text; seen in the pictures of `people_check.py` join |
| C4 | Tonight's names to tap, hidden when there are none, refreshed while open | join page, "Already here? Tap your name.", with the microphone each one holds | `people_check.py` join, `names_check.py` claim; refreshed while open: no browser test: drawn with every state; read in the code |
| C5 | Name without a phone: claimed at once. Name on another phone: asked first | join page, sheet "Are you …?", also for a name taken a moment ago | `names_check.py` claim, `people_check.py` join |
| C6 | It got a phone meanwhile: the question comes then | the same sheet | `people_check.py` join |
| C7 | Typing a taken name: refusal and the question at once, own text when it is only on the list | join page and the same sheet | `people_check.py` join, `names_check.py` claim |
| C8 | Refusals: empty, taken, name of a microphone, unknown any more, TV does not answer | under the name field, or in the sheet if it is open; typing clears them | `people_check.py` join; "later": no browser test: the same function shows it; read in the code |
| C9 | Join button disabled while waiting | join page; free again after 10 s without an answer, which is said (new) | `people_check.py` silences |
| C10 | Name taken over by another phone: "… is on another phone now. Who are you?"; sheets close, listening stops | join page | `names_check.py` claim (page and text); listening stops: no browser test: nothing plays in this check; read in the code |
| C11 | Removed by somebody, or evening ended: back to joining, begins at Songs; the summary stays until it is closed | join page | `people_check.py` names, end; `names_check.py` remove, end_unsung, end_sung |
| C12 | Change my own name; no Remove there | People and microphones, own row with the pencil | `people_check.py` names |

## D. Songs

| # | What | Where it is now | Test |
|---|---|---|---|
| D1 | Search over title and artist, forgiving, best first, a button to empty it | Songs, grouped: in the title, by the artist, title and artist together | `parts_check.py` search, `song-search.test.ts` |
| D2 | How many songs, in the field | the same | `sofa_page_tests` every_text_of_the_page_is_there_in_both_languages; seen in the pictures |
| D3 | Everywhere, Artist, Title | gone, agreed: the groups say it | `parts_check.py` search |
| D4 | All or duets | a quick filter under the search, and in the filters | `parts_check.py` filters |
| D5 | Language, genre, decade, favourites, with counts | Filter and sort, also "Not sung yet" | `parts_check.py` filters |
| D6 | Twelve of a kind, more on request, chosen ones always there | the same | no browser test: the stand-in has fewer than twelve of a kind; read in `drawFilters` |
| D7 | Show so many songs, clear all, a tap outside closes | the same | `parts_check.py` filters; the tap outside: `sofa_check.py` scores, on the song's sheet, which has the same line |
| D8 | How many filters are on, each as a chip that turns it off | a number on the filter button, chips above the list | `parts_check.py` filters |
| D9 | Filters stay when the songs come anew | the same | `parts_check.py` filters |
| D10 | Order by name, most sung, best liked, best fit | in Filter and sort | `parts_check.py` after_a_song, filters and sort_by |
| D11 | Title, artist, duet, + | with a cover, or drawn rings and initials | `parts_check.py` queue; `stage_check.py` covers |
| D12 | A hundred at a time, "More songs" | gone, agreed: the list goes on by itself | `stage_check.py` covers |
| D13 | Nothing found, with or without filters | the same two texts | `parts_check.py` search; the one with filters: no browser test, read in `showSongs` |
| D14 | Surprise me, no repeats, another one | first quick filter; the stage's button when the queue is empty | `parts_check.py` surprise and filters |
| D15 | Make a song | the chip "Make a song" after "Surprise me"; "Not here? Make a new song" under the hits, and when nothing is found | `parts_check.py` search |
| D16 | List and numbers renew without losing the search | the same | `parts_check.py` filters and after_a_song |
| D17 | Another tab begins at the top | changed: each tab comes back where it was left, a second tap goes to the top | no browser test: read in `openTab` |

## E. The song's sheet

| # | What | Where it is now | Test |
|---|---|---|---|
| E1 | Title, artist, close | with the cover; the title is never cut | `parts_check.py` surprise, `stage_check.py` whole_names |
| E2 | Sung how often, liked, words, not rated yet | the same; how many rated it is gone, agreed | `parts_check.py` after_a_song |
| E3 | Listen on this phone, with a time line | the same | `parts_check.py` listen; on an iPhone: not tested, `listening_works_in_webkit` needs a display and is run by hand |
| E4 | A jump before the length is known is done later; one drag, one request | the same | one drag: `parts_check.py` listen; the waiting jump: no browser test, read in `song.js` |
| E5 | Chorus, only when it is known | the same | `parts_check.py` listen |
| E6 | Why it cannot be heard | under the time line | `parts_check.py` listen |
| E7 | Silence with the sheet closed, another song, without a name | the same | the sheet: `parts_check.py` listen; the others call the same `stopListening` |
| E8 | The words; in a duet, whose line it is | the same | `parts_check.py` words |
| E9 | Why there are no words | the same | `parts_check.py` listen |
| E10 | Who sings, all of tonight, as many chosen as there are microphones, never fewer than four | a sheet of its own, behind a button that names them | `parts_check.py` everybody |
| E11 | A microphone's voice without a name | the same, with its mark | `sofa_check.py` unnamed_voice |
| E12 | Duet: each in a voice | the voice's button beside the name; new: Swap | `parts_check.py` everybody, `sofa_check.py` run |
| E13 | Four at most | changed: as many as there are microphones, four with fewer; the TV refuses more too | `parts_check.py` everybody, `eight_check.py` everybody |
| E14 | Someone else, by name | the same | `parts_check.py` everybody |
| E15 | How hard, for each singer | the same | `sofa_check.py` run |
| E16 | Nobody chosen: no way to add | changed: the list of who sings opens and says why | `stage_check.py` not_added and who_left |
| E17 | Whoever left drops out of the choice | the same, also with only the song's sheet open; nobody left: as E16, with the name of who left | `stage_check.py` refreshes and who_left |
| E18 | To the end of the queue, or next | the same; new: Undo in the message, a + beside every song, and one tap adds one song however slow the line | `stage_check.py` one_tap, `parts_check.py` queue, `sofa_check.py` run, `start_tests` undo_takes_out_what_was_added_and_twice_does_no_harm |
| E19 | Why the TV did not take it | above the two buttons; the choice stays, but for a singer the TV does not know any more: the next tap adds for the others. With the sheet closed it is a message with the song's name | `stage_check.py` not_added and who_left, `slow_check.py` add |

## F. Queue

| # | What | Where it is now | Test |
|---|---|---|---|
| F1 | What is on, and its state | the stage, on every page; one line on the pages below Tonight, large there only for stars, "Is Blue yours?" and no microphone. New: it says when all the songs that wait are not available | `stage_check.py` flow, for_this_song, idle, below_tonight and only_gone |
| F2 | Start the next song | the stage: one tap; it can be taken back while it counts down, from this phone at once: only a double tap on Start does not. Beside Start stands the song it starts, also while the stars are open. Loading for long says "Loading…" and ends with what became of it | `stage_check.py` flow, one_tap and stars_in_one_line, `slow_check.py` starts and ends, `start_tests` a_start_is_taken_back_once_and_never_another_one |
| F3 | Who sings it, voices, microphones; "Whoever holds a microphone" | the row in the queue; new: under the queue, the covers of what was sung tonight (`stage_check.py` sung_tonight) | `sofa_check.py` queue_and_controls and unnamed_voice; that nobody is named: no browser test, read in `queue.js` |
| F4 | "next"; not available | the next one stands on the stage; the other is dimmed and says so | the stage: `parts_check.py` queue; dimmed: no browser test, read in `queue.js` |
| F5 | The queue is empty | the same | `parts_check.py` queue |
| F6 | The same song twice | two entries | `parts_check.py` many |
| F7 | Who sings a queued song | a tap on the row, Who sings; the next one: from the stage | `parts_check.py` everybody |
| F8 | "Save who sings" | gone, agreed: every tap is kept at once; "Saved" is read out | `parts_check.py` everybody |
| F9 | Sing it now, up, down, remove, cancel | drag by the handle or its arrow keys, To the top, Remove with Undo, which says where the song came back; Sing now between songs only, agreed | `parts_check.py` queue, `sofa_check.py` queue_and_controls and move_and_restore, `stage_check.py` undone |
| F10 | Unsaved singers are saved first | nothing is left unsaved | `parts_check.py` everybody (closed while saving) |
| F11 | Why the TV refused | the message, in the phone's words; a blocked song: "Sing it anyway" | `stage_check.py` refused |

## G. Sound and the running song

| # | What | Where it is now | Test |
|---|---|---|---|
| G1 | State and title; nothing plays | the stage | `stage_check.py` flow and idle |
| G2 | Play, pause, go on | the stage's button | `stage_check.py` for_this_song |
| G3 | Start again, skip | the opened song, and the stage while paused: held for a second, or two taps, also with the keyboard | `stage_check.py` holding |
| G4 | Time line, moved with a finger | the opened song | `stage_check.py` time_line |
| G5 | Skip the intro, while there is one | the stage | `stage_check.py` for_this_song |
| G6 | Everything, music, original singer, our voices | Sound | `stage_check.py` sound, `sofa_check.py` sound |
| G7 | A held slider is not moved by a refresh | the same | `stage_check.py` sound and time_line |
| G8 | Why a command was refused | the message; new: why a song does not load is in the phone's language too, not the TV's | `stage_check.py` refused, `reason_check.py` |

## H. For this song

| # | What | Where it is now | Test |
|---|---|---|---|
| H1 | Speed; another one than the four gets its own button | More: from the opened song, and from Sound, so with an empty queue too | `stage_check.py` for_this_song and always_more |
| H2 | Speed round | More: from the opened song, and from Sound, so with an empty queue too | `stage_check.py` for_this_song |
| H3 | Hide the words, in steps, each named and explained | More: from the opened song, and from Sound, so with an empty queue too | `stage_check.py` for_this_song and always_more, `sofa_check.py` game |
| H4 | Hide the notes, the points | More | `stage_check.py` for_this_song, `sofa_check.py` game |
| H5 | Duet: who sings which voice, swap | the opened song names who sings, with the microphone and the part; one without a name only if somebody sings into it. More swaps the voices until the song counts down | `stage_check.py` duet and whose_microphones |
| H6 | Keep for the next songs | More: from the opened song, and from Sound, so with an empty queue too | `stage_check.py` for_this_song and always_more |
| H7 | Sound or Game | gone, agreed: Sound and More | – |

## I. Music between songs

| # | What | Where it is now | Test |
|---|---|---|---|
| I1 | Only while no song runs | Sound | `stage_check.py` sound, `parts_check.py` music and sing |
| I2 | On, off, what plays | the same | `parts_check.py` music, `stage_check.py` read_out (another track is told) |
| I3 | Another one; locked while it changes | the same | `parts_check.py` music |

## J. After a song

| # | What | Where it is now | Test |
|---|---|---|---|
| J1 | I liked it, words and notes fit, each alone | the stage, on every page, with title and artist; as one line, also with a sheet open, a star opens it | `stage_check.py` flow and stars_in_one_line, `parts_check.py` after_a_song |
| J2 | Own stars come back and can be changed | the same | `stage_check.py` rating |
| J3 | A refused star goes back | the same, and the message says why | `stage_check.py` rating |
| J4 | Closed for good on this phone | the same | `stage_check.py` rating |
| J5 | Close the scores on the TV | under the card on the stage | `parts_check.py` after_a_song; "closed already": no browser test, the text is checked by `sofa_page_tests` |

## K. Tonight

| # | What | Where it is now | Test |
|---|---|---|---|
| K1 | Scores by points, me marked, a singer without a name as their microphone; text before the first song | Tonight, ranking with a line in the microphone's colour | `tonight_check.py` home |
| K2 | What I sang: title, points, % of the notes, my part of a duet; again | Tonight, Sung tonight, Only mine; "Again" is a + that adds it at once, with Undo; a tap on the song opens its sheet. New: Everybody shows what all sang. Without a song it says so instead of hiding | `tonight_check.py` sung, `sofa_check.py` scores |
| K3 | Again only while the song is in the library | Sung tonight: such a row has no + | `tonight_check.py` sung |
| K4 | End the evening, only if there is something to end; the question; no | Tonight, last row; "Not yet", X or Escape | `tonight_check.py` home, end and late (scores that come late move no row from under the finger) |
| K5 | A song is running; could not be ended | the row is off and says "After this song"; both refusals stand in the question | `tonight_check.py` end, `parts_check.py` sing (the server's refusal) |
| K6 | Nothing sung: a message | the same, on the join page | `tonight_check.py` end |
| K7 | Summary: number of songs, best score, average and songs per singer, every song with singers and points; stays | a page of its own instead of a sheet, without tabs, until Close; then the join page | `tonight_check.py` end, `parts_check.py` end, `names_check.py` end_sung |

## L. Microphones

| # | What | Where it is now | Test |
|---|---|---|---|
| L1 | All microphones: colour, mark (plain, striped, dot, ring), own name or "Microphone n" | Tonight > People and microphones | `people_check.py` mics (striped, dot, ring); plain: no browser test: the stand-in app has none; it is the disc without a mark |
| L2 | Free; holder ("(me)"); singing now; somebody without a name; switched off, without buttons | second line of each microphone | `people_check.py` mics |
| L3 | Take, Give, Pass, Name | buttons of each microphone; free again after 10 s without an answer, which is said (new) | `people_check.py` mics, voice, silences; `names_check.py` give |
| L4 | Give and Pass: the others, who puts which microphone down, somebody else with a new name | sheet "Who gets …?" | `people_check.py` mics; `names_check.py` give |
| L5 | Naming a voice: "Who is that?", "It's me", names, a new name, Save, "Leave it as …" | sheet "Who is that?" | `people_check.py` voice ("It's me", "Leave it as …"); saving another name there: `people_check.py` voice, refused only; saved: no browser test: the same command as "It's me"; read in the code |
| L6 | Refusals: empty, name of a microphone, no such singer, not set up, named already, TV does not answer | in the sheet, as a message if none is open | `people_check.py` mics, voice; taken, "not yet": no browser test: the same function shows them; read in the code |
| L7 | My next microphone: keep it, who passes it, from the table, none free; my part in a duet | the stage, before and during a song and beside the stars; that it is me who has none is said in its one line too. The part in the opened song. New: "Take one" when I have none. After a song nothing is said about microphones until the TV has planned the next one | `stage_check.py` microphones, whose_microphones and stars_in_one_line |
| L8 | Hint: no need to tap at all | under the microphones | no browser test: fixed text; seen in the pictures of `people_check.py` mics |
| L9 | Sheet follows the state while open, closes if the microphone is switched off | both microphone sheets | `people_check.py` mics, voice |
| L10 | "Is Blue in your hand?", with the planned and the heard one | the stage, also over an opened song and over sheets, where only the heard one is named; its name is never cut | `stage_check.py` is_it_yours, `sofa_check.py` microphones; that a refused answer is said there: no browser test, read in `answerMine` |

## M. Singers

| # | What | Where it is now | Test |
|---|---|---|---|
| M1 | Everybody of tonight, me marked, "No phone" | People and microphones, Tonight's singers | `people_check.py` names |
| M2 | Rename or remove anybody; what removing does is said before | sheet of a name | `people_check.py` names, `names_check.py` remove. Changed: "Tap a name to change or remove it" is now the pencil, and read out by a screen reader |
| M3 | Add somebody without a phone; hint | row "Somebody else", hint under the list | `people_check.py` names |
| M4 | "Nobody yet. Pick up a microphone and say something, or add a name." | Gone: whoever sees the page is on the list, so it is never empty | none needed |
| M5 | Refusals in the sheet; name field focused, Enter saves | sheet of a name | `people_check.py` names (empty, taken, unknown, TV does not answer); focus and Enter: no browser test: read in the code |

## N. Making a song

| # | What | Where it is now | Test |
|---|---|---|---|
| N1 | YouTube link or words, filled with the song search; Search; No results | Make a new song, a page instead of a sheet | `tonight_check.py` make |
| N2 | Results with title and length, the first chosen, another by a tap | the same | `tonight_check.py` make |
| N3 | Who sings it, with levels and someone else | the same, row "Who sings", the list of every song | `making_check.py` check_language; levels and someone else: the same list, `sofa_check.py` run and `people_check.py` |
| N4 | Find the words, or paste them | the same; pasted words may not be empty | `tonight_check.py` make |
| N5 | Singing continues meanwhile; Make it and add it to the queue | the same | `tonight_check.py` make (the button); the sentence: seen in the pictures |
| N6 | Title, five steps, minutes left; read out | the same, with a line; also in its row in Tonight | `tonight_check.py` make; read out: no browser test: needs a screen reader; `aria-live` is on it |
| N7 | YouTube holds back, asks again by itself at a time | the same, also in its row in Tonight | `making_check.py` check_language, `tonight_check.py` make |
| N8 | Change who sings while it is made; too late when it is ready | the same; changed: each tap is kept at once, no Save | `making_check.py` check_language, `tonight_check.py` make |
| N9 | Stop making it, Stopped; Ready and in the queue | the same, also in its row in Tonight | `tonight_check.py` make, `sofa_check.py` make_song |
| N10 | Why it failed (15 reasons and the engine's own sentence); Try again only where it helps; words field, needed for missing words | the same, also in its row in Tonight. New: Choose another video goes back to what was found | `making_check.py` check_language (all of them) |
| N11 | Busy, no longer available, unavailable, who sings refused | under the buttons | `tonight_check.py` make |
| N12 | Goes on when the page is closed; found again after a refresh in the same tab | the same; a failed one is found again too | `tonight_check.py` make, `making_check.py` check_language |
| N13 | Closes only with Back | a page now; Back goes to where it was opened, Songs or Tonight | `tonight_check.py` make |
| N14 | Progress does not overwrite what somebody is choosing | the same | `making_check.py` check_language |
| N15 | One request at a time, buttons off | the same | `tonight_check.py` make |

## O. Settings

| # | What | Where it is now | Test |
|---|---|---|---|
| O1 | The 11 pages | Tonight, Settings | `tonight_check.py` settings |
| O2 | Open settings on the TV; not in a song | Settings, last row; new: a message says it is done | `tonight_check.py` settings |
| O3 | Microphones: default difficulty; name, colour, mark, device, channel, gain, gate, mix, delay, calibrate, off for tonight, forget (twice) | Settings, Microphones: a tab for each microphone, up to eight and in two columns from five on, colours as dots | `tonight_check.py` microphones and every_row, `eight_check.py` settings; channel and calibrate only as switched off: no browser test for a tap: the stand-in has no device; same kinds of rows |
| O4 | Channel and Calibrate off without a device, Calibrate also in a song | the same | `tonight_check.py` microphones; in a song: no browser test: the server decides it, the page shows any row that is off |
| O5 | Sound: delay, hold the picture back, five volumes, output device, refresh the list | Settings, Sound and timing | `tonight_check.py` sound and every_row |
| O6 | Game: hide notes, points, words; speed round | Settings, Game | `tonight_check.py` settings and every_row |
| O7 | Effects, scan folders, USDB, PIN, backups, TV language, pause key, log | Settings, a page each; "Language" is now "Language of the TV" | `tonight_check.py` every_row; the pause key is only shown |
| O8 | Sliders with − and +, value, off at the ends | the same; new: quick taps all count | `tonight_check.py` sound |
| O9 | Text with Save, list, switch, button, Tap again to confirm | the same; Save is there once the text differs | `tonight_check.py` microphones and every_row |
| O10 | One change at a time; then what the TV really has | changed: the page is not locked, further changes wait their turn, so focus and quick taps are kept | `tonight_check.py` sound and refused |
| O11 | Unavailable; changed; between songs; could not apply; TV does not answer | above the rows, and the row shows what the TV has | `tonight_check.py` refused |
| O12 | The open microphone stays open; back to the pages | the same | `tonight_check.py` microphones |

## P. Language, accessibility

| # | What | Where it is now | Test |
|---|---|---|---|
| P1 | English or Polish, everything at once | on the join and PIN pages, and in Tonight | `people_check.py` pin, `stage_check.py` blocked |
| P2 | The phone's own language first | the same; if another one was picked and cannot be fetched, the one shown stays | `phone_texts_tests`, `words_check.py` |
| P3 | Plurals, numbers and times in that language | the same | `parts_check.py` after_a_song and filters; every check runs in English and Polish |
| P4 | Names for buttons without text | the same | `sofa_page_tests` every_text_of_the_page_is_there_in_both_languages, `stage_check.py` read_out (the search after a change of language); not heard with a real screen reader |
| P5 | Pressed or not; sliders say their value | the same | `stage_check.py` for_this_song, `parts_check.py` music, `sofa_check.py` game |
| P6 | Read out by itself | the same places | the music track: `stage_check.py` read_out; the others: no browser test: needs a screen reader; the elements have `role=status` or `aria-live` |
| P7 | Messages and refusals were not read out | changed: they are | as P6 |
| P8 | Everything by keyboard, Enter in the fields | the same; new: Escape closes the uppermost sheet or the opened song and the focus goes back; from the star in the one line it goes to the stars | `stage_check.py` with_keys, holding, read_out and stars_in_one_line, `parts_check.py` queue, `people_check.py` pin |
| P9 | The phone's Back button leaves the page | the same | – |

## Q. With more than four microphones, and a duet of both voices

New, a script of its own (`eight.js`, `eight.css`) that comes once the TV has more than four microphones; until it is there, or if it
cannot be fetched, everybody can be chosen as with four, and it is asked for again with the next state. All of `eight_check.py` runs in
English and Polish with eight microphones, and in Polish with the numbers 1, 2, 3, 4, 6 and 8. That it is asked for again: `eight_check.py` lost.
With four nothing of it is on the page.

| # | What | Where it is now | Test |
|---|---|---|---|
| Q1 | My place on the TV before a song of five or more, and before a duet of both voices with two to eight: a small picture of its rows and words with my line in my microphone's colour, and in words. Nothing for one voice with four | the stage, under the microphone I take. Worked out as on the TV, by the same table of cases (`packages/game-view/test/rows-cases.json`) | `eight_check.py` table, places, both_voices and few |
| Q2 | ▲ the upper voice, ▼ the lower one, never filled: nobody stands with the other voice | on the stage in words; at the names in the opened song of a duet of both voices; with five or more also who sings, the queue and the running song | `eight_check.py` both_voices, few, queue and sung |
| Q3 | Who sings: one line for each, in a duet with both signs; how hard and which microphone behind a button; how many are chosen in the button that adds | the sheet | `eight_check.py` everybody and both_voices |
| Q4 | "you and 6 others" instead of five to eight names | the stage, a song's sheet, a song being made | `eight_check.py` places; a song being made: `eight_check.py` makers counts them only |
| Q5 | Eight singers: the queue, the running song, its rating, tonight, sung tonight, the evening's summary, people and microphones, the join page | where they are with four, and nothing is cut off at 360 px but a long title on the running song's line, as with four | `eight_check.py` queue, sung, evening, people and claiming |
| Q6 | Its words in the phone's language, changed with the others | the same | `eight_check.py` another_language, `sofa_page_tests` the_script_for_eight_gets_every_field_and_text_it_reads |

## R. The phone as a microphone

New. A script of its own (`phone.js`, `phone.css`, the worker `phone-sender.js`) that comes once a phone may be wanted; a party with
free microphones and nobody who asks never fetches it. `phone_mic_check.py` runs in English with a WebSocket and in Polish with a PIN,
short requests and the sound read through WebAudio. No check runs on a real phone or in Safari.

| # | What | Where it is now | Test |
|---|---|---|---|
| R1 | "Use my phone" when no real microphone is there or free for me | the stage, in place of "Take one"; during the song before mine too | `phone_mic_check.py` offered_on_the_stage and during_the_song_before; also with two real microphones |
| R2 | A phone although there are microphones, quietly | under the list in People and microphones, and the last row where I pass on or name my own | `phone_mic_check.py` chosen_quietly and whole_way |
| R3 | "All microphones are taken", once | a message, on coming in, on Songs with nothing open | `phone_mic_check.py` stopped_refused_and_taken |
| R4 | What the browser's warning will say and what to tap; back from it without passing | a sheet before leaving; a sheet on coming back | `phone_mic_check.py` whole_way and came_back |
| R5 | On the secure page: turn the microphone on, "we hear you" | sheets; the token is gone from the address, the PIN comes with it | `phone_mic_check.py` whole_way |
| R6 | A microphone that is refused: where to allow it, again or without | the sheet, by kind of phone | `phone_mic_check.py` stopped_refused_and_taken (Android words; the iPhone's are not seen) |
| R7 | While my song is on: dark and locked, mute and unlock by holding (or two taps), locks again after 15 s | over the page; the song’s line, with a lock, and the tabs stay below, dimmed and taking no tap | `phone_mic_check.py` singing |
| R8 | Not heard (locked, a call), one tap; weak Wi-Fi; battery under 15 % between songs (Android only) | the locked screen; the battery on the stage | `phone_mic_check.py` singing and low_battery |
| R9 | The phone among the microphones: Pass, Stop | People and microphones | `phone_mic_check.py` whole_way and stopped_refused_and_taken |
| R10 | The screen stays on; what a phone refuses goes to the app's log | wake lock, `report` | `phone_mic_check.py` reads the reports; that the screen stays on: no browser test |
| R11 | Opened again (the page was closed, another evening): one tap and it listens; the stage says "We hear you" | the sheet by itself; the stage, under the song to come | `phone_mic_check.py` opened_again; the page was opened again, not the whole browser |
| R12 | Eight phones at once, each with its own locked screen; a ninth is told that all places are taken | the same places; a message | `phone_mic_eight_check.py`, one browser with a page for each phone |
| R13 | How loud my voice is in the speakers, without Settings | Sound, under the voices of all; while locked: hold to unlock, the song’s line, Sound. A phone’s place also has its row in the room’s settings, and MIX and the test on the TV | `phone_mic_check.py` own_volume and speaker_mix; the TV’s settings: a picture only; the sound itself: not heard in a check |
