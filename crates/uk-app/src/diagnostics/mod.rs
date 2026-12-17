//! What is there when something went wrong: the log with its limits, what is never written into it, and the lines that
//! explain a computer that ran full or a window that froze. Ported from Ultrastar DJ's `App.axaml.cs` (Serilog's settings,
//! `CatchUnexpectedErrors`) and `Diagnostics/`.

mod hang;
mod log_file;
mod memory;
mod reports;
mod secrets;

pub use hang::{Hang, HangWatch};
pub use log_file::{AppLog, FILE_BYTES, KEPT_FILES, log_faults, newest_log};
pub use memory::{Memory, watch_memory};
pub use reports::{crash_report_folder, crash_reports};
pub use secrets::without_secrets;
