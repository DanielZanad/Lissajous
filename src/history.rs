//! The most recent audio, for views that look further back than one screen frame.

use crate::audio::Frame;

pub struct History {
    frames: Vec<Frame>,
    capacity: usize,
}

impl History {
    /// Remembers at least the last `capacity` frames.
    pub fn new(capacity: usize) -> Self {
        Self {
            frames: Vec::with_capacity(3 * capacity),
            capacity,
        }
    }

    pub fn push(&mut self, new: &[Frame]) {
        self.frames.extend_from_slice(new);
        // Trim only now and then: moving the rest to the front takes time.
        if self.frames.len() > 2 * self.capacity {
            let excess = self.frames.len() - self.capacity;
            self.frames.drain(..excess);
        }
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// The last `count` frames, oldest first, or fewer if there aren't that many yet.
    pub fn latest(&self, count: usize) -> &[Frame] {
        &self.frames[self.frames.len().saturating_sub(count)..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_latest_frames_in_order() {
        let mut history = History::new(100);
        assert!(history.latest(10).is_empty());

        let all: Vec<Frame> = (0..1000).map(|i| [i as f32, 0.0]).collect();
        for block in all.chunks(7) {
            history.push(block);
            assert!(history.frames.len() <= 200);
        }
        assert_eq!(history.latest(100), &all[900..]);

        history.clear();
        assert!(history.latest(10).is_empty());
    }
}
