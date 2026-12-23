# Documentation

Documentation of the song engine: how it works and why. How to run and change it is in [its README](../README.md), the rules
for the whole project in [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Where things live

| Folder | Contents |
|---|---|
| [architecture/](architecture/) | How the system is built: components, the AI pipeline, UltraStar domain rules |
| [features/](features/) | Design specs of individual app features |
| [development/](development/) | Running and testing |
| [decisions/](decisions/) | Architecture Decision Records (ADRs): why things are the way they are |
| [plans/](plans/) | How bigger pieces of work were planned, and open ideas |
| [known-issues.md](known-issues.md) | Known limitations and test cases |

## Index

**Architecture**
- [Overview](architecture/overview.md): components, processes, data storage
- [AI pipeline](architecture/pipeline.md): from audio to UltraStar `.txt`, as currently implemented
- [AI models](architecture/ai-models.md): the models and their licences
- [UltraStar grid, beats & GAP](architecture/ultrastar-grid-gap.md)
- [BPM / GAP change recalculation rules](architecture/recalculation.md)

**Features**
- [Overview](features/overview.md): what can be done with a song
- [YouTube import](features/youtube-import.md)
- [USDB lookup](features/usdb-lookup.md): offering the song's chart from USDB
- [Song tags and drafts](features/song-tags.md): tags such as Christmas, and the draft status, in `#TAGS`
- [Projects from another data folder](features/session-import.md): copying another computer's projects
- [Saving a library song](features/library-songs.md): what a save changes in the chart file, and the copies it keeps
- [Backup](features/backup.md)
- [Cleanup sections](features/cleanup-sections.md)
- [Segment-local regenerate](features/segment-regenerate.md)
- [Vocal trace vs mic lines](features/vocal-trace-vs-mic.md)
- [Vocal tracing strategy (Analyze 5s)](features/vocal-tracing-strategy.md)
- [Keyboard shortcuts](features/shortcuts.md)

**Development**
- [Commands](development/commands.md): starting the engine by hand
- [Testing](development/testing.md): automated tests and the evaluation harness

**Decisions**
- [0001: Keep the Python sidecar](decisions/0001-keep-python-sidecar.md)
- [0002: Forced alignment of user lyrics](decisions/0002-forced-alignment-of-user-lyrics.md)
- [0003: GAME decides syllable pitches](decisions/0003-game-note-model.md)
- [0004: Play YouTube previews through the backend](decisions/0004-youtube-preview-through-the-backend.md)

**Plans**
- [Forced alignment of user lyrics](plans/forced-alignment.md)
- [Duets](plans/duets.md): two singers, assigned by hand in the editor
- [Backlog](plans/backlog.md): open ideas and tasks not planned yet

## Conventions

- File names are lowercase-kebab-case (`segment-regenerate.md`).
- Every document starts with its title and a status line:
  `> **Status:** Current | Draft · **Last updated:** YYYY-MM-DD`
- Documents describe the **current** state. History is in git; the reasons
  for important choices go in `decisions/`.
- When a document becomes outdated, update it or delete it.
- New decision records: copy [decisions/template.md](decisions/template.md) and use the next number.
