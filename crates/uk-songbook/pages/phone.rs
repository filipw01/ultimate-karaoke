// What the phone as a microphone needs, joined when the crate is built: a script the page asks for when somebody wants it.
// The server puts `PHONE_TEXTS` before it, the "phone." words of each language.
concat!("const PHONE_STYLE = `\n", include_str!("sofa/phone.css"), "`;\n", include_str!("sofa/phone.js"))
