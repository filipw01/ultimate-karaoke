# The interface: a TV and the phones around it

Approved by the owner on 2026-12-18, screen by screen. This folder is what the interface is built from: the
drawings are HTML files (open them in a browser), and the rules below say what the drawings cannot.

The app is for a few friends on a sofa in front of a TV. Phones drive it. There is no host at a desk, no microphone for
announcements, no headphones and no second screen.

## Drawings

| File | Screens | State |
|---|---|---|
| `tv-singing.html` | Singing with four singers; two singers when the video did not load | current |
| `tv-microphones.html` | Start of the evening; between songs; phone "Who sings this?"; phone "Name a voice" | current |
| `tv-result.html` | "TV 5 · The result" | current. Its "TV 4 · Singing" is replaced by `tv-singing.html` |
| `tv-settings.html` | Settings: Microphones; Sound and timing | current, and the pattern for every other settings page |
| `tv-workshop.html` | "Workshop: making songs" | current. Its first screen is replaced by `tv-microphones.html`, its last by `tv-editor.html` |
| `tv-editor.html` | The note editor | current |
| `phones-controls.html` | Controls (sound, game), Microphones, "Is this yours?", Set up a microphone, Make a song, While it is made, Room | what a phone can do is current; look and places are replaced by rule 25 |
| `phones-basics.html` | Join, Songs, "I'll sing this", Queue, My turn, Tonight | current, with two changes: Join asks for a name only (no colour); look and places are replaced by rule 25 |
| `tv-navigation.html` | The row of places (variant A); the pause screen; Settings as a place | current (owner, 2026-12-23), with rule 1: the row also stands on the start, between songs and pause screens |
| `tv-songs.html` | Songs (variant A), filter and sort, a song opened, "Surprise me", the queue | current (owner, 2026-12-23); variant B is not built |
| `tv-sessions.html` | Singing sessions, summary, charts; the questions | current (owner, 2026-12-23) |
| `tv-workshop-list.html` | The Workshop's list: being made, needs you, waiting, ready | current (owner, 2026-12-23), replaces the list in `tv-workshop.html` |
| `new-pages.html` | Index of the four above, today and new, with where every feature went | current |
| `tv-start.html` | "TV 1 · Nobody is singing yet" (the code to scan) | current. Its other two screens are replaced by `tv-microphones.html` |

The names, numbers and lyric lines in the drawings are invented; some titles are those of real songs. Colours, proportions and wording are meant.

## Rules

1. **One window, on the TV.** Its states: start of the evening, between songs, singing, the result, paused. A row
   **"Sing · Songs · Singing sessions · Workshop · Settings"** stands at the top of every screen without a running song,
   start, between songs and pause included (owner, 2026-12-23: "make sure common navigation don't disappear when
   changing pages, it's pretty disturbing"). It is one element that stays: on a change of page only the content under it
   changes, and neither the row, nor the foot with the music, nor the ground moves, blinks or is drawn anew. From the
   countdown to the end of the result it is away, and comes over the picture on Tab only when the song is paused.
2. **Singing.** The song's video fills the screen. One to four lanes are stacked in a fixed area and share it:
   one singer has one tall lane, four have four. A lane shows the singer's name, the microphone's badge and the
   points, and is drawn in the microphone's colour and mark. The notes are soft pills with round ends (owner,
   2026-12-19): a note to sing is pale and has no outline, what was sung is filled with the microphone's colour
   and mark; the white or black bar style of before is gone. Lyrics are one line with the next line under it,
   smaller than the lanes, **between the lanes, as near the middle of the screen as the lanes allow** (owner,
   2026-12-22; `tv-singing.html` still has them below): one singer: lane, lyrics; two: lane, lyrics, lane; three:
   two lanes, lyrics, lane; four: two, lyrics, two. Time is a thin line along the bottom edge over the full width, with the time left in
   small type above it. Nothing else is on the screen while a song runs: no button of any kind.
   **A duet with both voices sung** (owner, 2026-12-28, from drawings), from two singers up: the first voice's words are at the very top
   with its lanes right under them, the second's at the very bottom with its lanes right over them; spare room is in the middle, and nobody
   stands on the other voice's side. Each box of words names its voice (▴, ▾) and shows the badges of those who sing it. The same words
   stand at both places, marked "together". Where several sing a
   voice, its words fill in cream. The phone's small picture of the TV shows the same.
   **A wait of 4 s or more before a line** (owner, 2026-12-28), from the line before or from the song's start, is counted down to its first note,
   in every song. While the line before is sung, "· in N s" follows the small next line. Once it is over, the coming line stands dimmed,
   with "goes on in N s" ("start in N s" before the first line) above it until the lead-in bar takes its place. Hidden words stay hidden; the
   count still shows.
3. **No video.** The song starts on time. The screen shows the cover's colours, slowly drifting; no square, no
   title card, no error. A video that arrives late fades in.
4. **Settings.** The ⚙ is small and is shown at the start of the evening and on the pause screen, never over a running song
   (Esc, or Pause on a phone, pauses). Settings is a place in the row, not a window: the pages are listed on the left, in type
   that can be read from the sofa. Every setting the app has is there. The same pages open on a phone under Tonight, Settings.
5. **Sliders in the settings.** Every number is set with a slider that has a small − at its start and a small +
   at its end for single steps. The value is shown in small type beside the slider, or above it where room is tight. Values are
   not typed.
6. **Microphones have an identity** that a household sets up once: a name, a colour, a mark (plain, striped,
   dotted, ring) for microphones that look alike, and the device with its channel. Nothing about it is specific
   to the owner's set.
7. **Singers are names.** A phone is optional for a singer. Whoever picks up a microphone and is heard is in;
   with no name they sing as the microphone ("Red, taped"). Anyone with a phone can name a voice or add a singer
   who has no phone. Points belong to the singer, whichever microphone they hold.
8. **Who takes which microphone.** Before each song the TV says it for every singer: the one they hold already,
   otherwise a free one, and who hands it over. Being heard in it is the confirmation. The song starts when every
   singer was heard, or with Start on any phone, or Enter. Before the start, a voice in exactly one unexpected
   microphone swaps the plan, and the TV shows the swap; the singer's phone, if any, asks "Is this yours?".
   During a song a microphone changes hands only with Pass or Take on a phone.
9. **Phones are the main way to drive it, and every phone may do everything** (plan, D19): choose songs for
   oneself and for others, the queue, pause, restart, skip, the volumes (music, original singer, our voices,
   everything), speed, speed round, blind mode, duet voices, naming voices, making a song, the settings.
   One phone in the room is enough; with none, the keyboard does it.
10. **Blind mode.** "Hide the words" stays the slider it is today, in its six steps from "none" to "all"
    (`LyricsHiding`). New beside it are two switches: "hide the notes" (the song is scored as usual) and "hide the
    points" (shown only at the end).
11. **Workshop.** Making songs and the note editor are in the same window, behind the hidden row, in the same
    look, in desk-size type, with every feature they have today. A song started from a phone shows up there;
    when it is ready the TV says so between songs and it joins the queue.
12. **One sound output.** The preview player, its output and everything else for a host at a desk are gone.
13. **English and Polish** for every text, as everywhere.

14. **The result stays until somebody closes it** (owner, 2026-12-22): Enter, Esc or a click on the TV, a button on
    any phone, or the start of the next song by hand. No countdown and no timer.
15. **The result's graph is of the song just sung** (owner, 2026-12-22): points over the song's time, all singers in
    one graph, each in their microphone's colour and mark. It replaces the graph of a singer's latest songs there.
16. **Music between songs** has a visible switch, its title and "another one" on the TV whenever no song runs, and
    the same three on every phone. Not only a slider in the settings.
17. **A song on a phone** can be looked at before it is chosen: listen to all of it on the phone with a slider to
    any place and a jump to the chorus, read its words, see how often it was sung and how it was rated. **Surprise
    me** opens the same sheet for a random song, with "another one"; closing the sheet dismisses it.
18. **After a song every phone asks for two ratings**: how you liked it, how well words and notes fit. No points there.
19. **The evening can be ended by hand**, on the TV and on a phone; its summary then shows on the TV, as that evening's
    page under Singing sessions, until somebody goes elsewhere.
    The first song still opens an evening, and six hours without a song still end one.
20. **Names belong to one evening** (owner, 2026-12-22). When an evening ends, by hand or by itself, tonight's singers,
    who holds which microphone, the last line-up and the queue are emptied. "End the evening" is there whenever any of
    that is left, also when nothing was sung. A phone keeps its own name and offers it for the next evening. The page
    that asks for a name also lists tonight's names: **"That's me"** moves a name to this phone, with its points and
    queued songs, and the phone that had it is asked who it is. Anybody can remove a singer, on a phone and on the TV;
    points already sung stay in the evening.
21. **A microphone can be claimed for somebody else** (owner, 2026-12-22): on a phone, a free microphone offers "Take"
    for oneself and "Give to…" with tonight's names and a new one; a held one can be passed on the same way.
22. **A past singing session can be removed** (owner, 2026-12-22), on the TV, after a question that says what goes: its
    songs' scores, also from charts, best scores and the count of plays. Songs and their ratings stay.
23. **The light theme is for the Workshop only** (owner, 2026-12-23): work at a desk. Everything read from the sofa is dark.
    Only the Workshop's own content turns light: the row, the foot and the ground stay dark there too, so that changing
    pages changes nothing around them. This goes before the drawing `work-light`.
24. **All questions share one pattern** (owner, 2026-12-23, `tv-sessions.html`): what goes and what stays, the safe answer
    in focus, the destructive one red.
25. **The phone page: from song to song without changing tabs** (owner, 2026-12-24). Its drawings hold real covers, so they are not
    here; the page itself and [the table of its functions](../../crates/uk-songbook/tools/phone_functions.md) are the reference.
    - Three tabs: Songs, Queue, Tonight. Above them, on every page after joining, **the stage**: one line while somebody sings
      (cover, title, who is next and with which microphone, pause); between songs a card with the next song and Start; after
      a song both ratings beside the next Start. It is one line while somebody scrolls or types, over an open sheet, and on
      the pages below Tonight. It never names one song beside a Start that starts another.
    - What is needed for every song is on the stage. What is needed often is one tap away (search, + with Undo, who sings,
      the opened song). What is rare is under Tonight: people and microphones, sung tonight, making a song, settings, the end.
    - Start can be taken back for three seconds. Restart and end are held, or pressed and confirmed without holding.
      "Sing now" is offered only between songs, "Sing next" always.
    - The look: plum ground, one tangerine button for the main thing to do, the stage in the colour of the song's cover.
    - Nothing moves from under a finger when an answer comes late, no message covers a button, and a button without an answer is
      free again after a while and says so. The first opening stays under 70,000 bytes in both languages.
26. **Five to eight singers** (owner, 2026-12-28, from drawings; up to four nothing changes). Lanes stand in rows of two, in the order of
    the microphones; the last of an odd number has a full row. The words are below the second row. Nothing moves during a song.
    - One rule for all screens: `packages/game-view/src/rows.ts`, with its cases in `test/rows-cases.json`; the phone follows the same cases.
    - A duet: as in rule 2. A voice's rows, counted from its words, for one to seven singers: 1 · 1+1 · 2+1 · 2+2 · 3+2 · 3+3 · 3+2+2; at most four
      rows on the screen, all equally high. With up to four singers in all, every lane has a full row, also three of one voice: side by side is
      only for more than four (owner, 2026-12-28). If nobody sings one of the voices, it is laid out like a song with one voice.
    - The result: a card with its place for everybody, and the graph shows who is ahead and behind instead of the points.
    - Numbers 5 to 8 begin purple, orange, teal and white. Violet is too near blue for red-green colour blindness, mint too near green.
    - The phone shows a small picture of the TV with one's own place. What only more than four microphones need is loaded after the page.
27. **The next song, between songs** (owner, 2026-12-28, from drawings with real songs): it is what is seen first. Its cover is large on the left;
    beside it "Up next", title, artist and the singers' cards. "Waiting for …" is plain text, not a button. Later songs are a strip with two and
    "+N more". The foot has neither ⚙ nor "Singing sessions", the row has both; "End the evening" shows there only while the remote, the
    mouse or Tab is in use. A cover under 500 px is not stretched but stands in a frame of its own blurred colours; without one there is a
    pattern with the artist's initials.
28. **A phone can be a microphone** (owner, 2026-12-28). It is one like the others: a colour, a holder, a place among the eight after the real ones; it
    goes with its person. The TV marks it with a small phone.
    - "Use my phone" is on the stage only when no usable microphone is free for this person. Else it is offered quietly: under People and
      microphones, and last where one's own microphone is passed on.
    - The way through the browser's warning is told on the phone, before the warning. **The TV says nothing about it** (owner, 2026-12-28).
    - While its person sings, the phone is dark and locked: mute and unlock are held; the song's line and the tabs stay in their places, dimmed.
    - Trouble never stops the song for the others. The lane says "no sound from the phone", and one tap on the phone brings it back.
    - It is heard in the speakers like any microphone, with its own MIX and test (owner, 2026-12-28: "don't make an exception"). Its voice takes a
      short way of its own there, about a tenth of a second plus the speakers' own delay; the scoring keeps its longer, safer one.
29. **A code to scan** (owner, 2026-12-28) is dark plum (`#1a1020`) on muted lavender (`#b9a5e0`), never inverted and never pure white, with 4 squares of
    quiet ground around it and nothing over it. Every code on the TV is a button: it opens the large one, on a card over the drifting dark
    ground, with the address, the PIN and one line of what to do. A click or any key closes it, and so does a starting song.

## Not drawn yet

- The editor's dialogs (tap the BPM, backups, song files, sing it again, split by vibrato, make a duet), the
  result of a song with four singers, and the settings pages other than those drawn. They follow the drawn ones.
- Two people who never give a name and share one microphone during an evening share its points.
