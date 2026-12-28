//! A phone's browser as a microphone. The way of a sample: the page's AudioWorklet → its Worker → HTTPS (`server`) → the
//! `Placer`, which puts it where it was sung → `PhoneBackend`, an `AudioBackend` like PortAudio's → `MicEngine`, unchanged.

pub mod backend;
pub mod certificate;
pub mod clock_fit;
pub mod lab;
pub mod placer;
pub mod protocol;
pub mod random;
pub mod server;
pub mod sim;
pub mod wifi;
