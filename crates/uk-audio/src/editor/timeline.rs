/// Song time with a loop, unrolled: a *virtual* sample number only ever grows, also when the loop jumps back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Timeline {
    /// First sample, and the one after the last.
    pub region: Option<(i64, i64)>,
}

impl Timeline {
    /// The song's sample at a virtual one.
    pub fn song(&self, virtual_sample: i64) -> i64 {
        match self.region {
            Some((start, end)) if virtual_sample >= end => start + (virtual_sample - end) % (end - start),
            _ => virtual_sample,
        }
    }

    /// Calls `visit(virtual sample, item)` for every item with `from <= virtual sample < to`, in order. `items` are
    /// sorted by `at`.
    pub fn each<T>(&self, items: &[T], at: impl Fn(&T) -> i64, from: i64, to: i64, mut visit: impl FnMut(i64, &T)) {
        let mut now = from;
        while now < to {
            // One stretch of the song without a jump.
            let song = self.song(now);
            let until_jump = self.region.filter(|(_, end)| song < *end).map_or(i64::MAX, |(_, end)| end - song);
            let length = until_jump.min(to - now);
            let first = items.partition_point(|i| at(i) < song);
            for item in items[first..].iter().take_while(|i| at(i) < song + length) {
                visit(now + at(item) - song, item);
            }
            now += length;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrolls_the_loop() {
        let timeline = Timeline { region: Some((100, 150)) };
        assert_eq!([0, 149, 100, 149, 100], [0, 149, 150, 199, 200].map(|v| timeline.song(v)));
        let mut seen = vec![];
        timeline.each(&[99i64, 100, 120, 149, 150], |i| *i, 90, 251, |v, i| seen.push((v, *i)));
        let first = [(99, 99), (100, 100), (120, 120), (149, 149)];
        let again = [(150, 100), (170, 120), (199, 149), (200, 100), (220, 120), (249, 149), (250, 100)];
        assert_eq!([&first[..], &again].concat(), seen);
    }

    #[test]
    fn without_a_loop_nothing_jumps() {
        let mut seen = vec![];
        Timeline::default().each(&[5i64, 10], |i| *i, 0, 10, |v, _| seen.push(v));
        assert_eq!(vec![5], seen);
    }
}
