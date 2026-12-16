//! Song time with a loop, unrolled: a *virtual* sample number only ever grows, also when the loop jumps back.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timeline {
    /// First sample and the one after the last.
    pub region: Option<(i64, i64)>,
}

impl Timeline {
    /// The song sample at a virtual one.
    pub fn song(&self, v: i64) -> i64 {
        match self.region {
            Some((s, e)) if v >= e => s + (v - e) % (e - s),
            _ => v,
        }
    }

    /// Calls `f(virtual, item)` for every item with `from <= virtual < to`, in order. `items` are sorted by `at`.
    pub fn each<T>(&self, items: &[T], at: impl Fn(&T) -> i64, from: i64, to: i64, mut f: impl FnMut(i64, &T)) {
        let mut v = from;
        while v < to {
            // One stretch of the song without a jump.
            let song = self.song(v);
            let left = match self.region {
                Some((_, e)) if song < e => e - song,
                _ => i64::MAX - v,
            };
            let n = left.min(to - v);
            let first = items.partition_point(|i| at(i) < song);
            for i in items[first..].iter().take_while(|i| at(i) < song + n) {
                f(v + at(i) - song, i);
            }
            v += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrolls_the_loop() {
        let t = Timeline { region: Some((100, 150)) };
        assert_eq!([0, 149, 100, 149, 100], [0, 149, 150, 199, 200].map(|v| t.song(v)));
        let mut seen = vec![];
        t.each(&[99i64, 100, 120, 149, 150], |i| *i, 90, 251, |v, i| seen.push((v, *i)));
        assert_eq!(vec![(99, 99), (100, 100), (120, 120), (149, 149), (150, 100), (170, 120), (199, 149), (200, 100), (220, 120), (249, 149), (250, 100)], seen);
    }

    #[test]
    fn started_behind_the_loop_plays_on() {
        // The engine drops a region that ends before the start; without one nothing jumps.
        let mut seen = vec![];
        Timeline::default().each(&[5i64, 10], |i| *i, 0, 10, |v, _| seen.push(v));
        assert_eq!(vec![5], seen);
    }
}
