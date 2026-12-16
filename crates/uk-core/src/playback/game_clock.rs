/// The single time authority during a song. 0 = game time 0 (audio start, after any `#VIDEOGAP` handling); `#GAP`,
/// lyrics and notes are all relative to this.
pub trait GameClock {
    /// Seconds of game time. Monotonic while running; frozen while paused.
    fn position_sec(&self) -> f64;

    fn is_running(&self) -> bool;

    /// How fast game time runs against real time (1 = normal, 0.5 = half speed to practise).
    fn speed(&self) -> f64;
}
