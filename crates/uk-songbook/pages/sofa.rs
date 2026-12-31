// The phone's page, joined from its parts when the crate is built: one answer carries all of it. The scripts are one script,
// so each may use what stands in the others; only `start.js`, the last one, runs anything of the page.
concat!(
    include_str!("sofa/head.html"),
    "<style>\n",
    include_str!("sofa/look.css"),
    include_str!("sofa/people.css"),
    include_str!("sofa/evening.css"),
    include_str!("sofa/mic-check.css"),
    "</style>\n</head>\n<body>\n",
    include_str!("sofa/icons.html"),
    // The pages inside `<main>`, then what lies over them.
    include_str!("sofa/pages.html"),
    include_str!("sofa/people.html"),
    include_str!("sofa/evening.html"),
    include_str!("sofa/over.html"),
    include_str!("sofa/people-sheets.html"),
    include_str!("sofa/evening-sheets.html"),
    // The server puts the search, the words and the library's version here.
    "<script src=\"/songbook-search.js\"></script>\n<script>\n",
    include_str!("sofa/base.js"),
    include_str!("sofa/songs.js"),
    include_str!("sofa/song.js"),
    include_str!("sofa/stage.js"),
    include_str!("sofa/queue.js"),
    include_str!("sofa/people.js"),
    include_str!("sofa/tonight.js"),
    include_str!("sofa/make.js"),
    include_str!("sofa/mic-check.js"),
    include_str!("sofa/room.js"),
    include_str!("sofa/start.js"),
    "</script>\n</body>\n</html>\n"
)
