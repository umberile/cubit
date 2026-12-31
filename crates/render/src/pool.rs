//! Hands out ranges of one large GPU buffer.

use std::collections::BTreeMap;

pub struct RangePool {
    /// Start to length. Neighbouring free ranges are always merged.
    free: BTreeMap<u32, u32>,
}

impl RangePool {
    pub fn new(capacity: u32) -> Self {
        RangePool { free: BTreeMap::from([(0, capacity)]) }
    }

    pub fn alloc(&mut self, len: u32) -> Option<u32> {
        let (&start, &have) = self.free.iter().find(|(_, &have)| have >= len)?;
        self.free.remove(&start);
        if have > len {
            self.free.insert(start + len, have - len);
        }
        Some(start)
    }

    pub fn release(&mut self, mut start: u32, mut len: u32) {
        if let Some(next) = self.free.remove(&(start + len)) {
            len += next;
        }
        if let Some((&before, &before_len)) = self.free.range(..start).next_back() {
            if before + before_len == start {
                start = before;
                len += before_len;
            }
        }
        self.free.insert(start, len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_released_becomes_one_range_again() {
        let mut p = RangePool::new(1000);
        let mut held: Vec<_> = (1..=40).map(|i| (p.alloc(i).unwrap(), i)).collect();
        assert_eq!(p.alloc(900), None);
        for w in held.windows(2) {
            assert!(w[0].0 + w[0].1 <= w[1].0);
        }
        while !held.is_empty() {
            let (s, l) = held.remove(held.len() * 7 / 11);
            p.release(s, l);
        }
        assert_eq!(p.free, BTreeMap::from([(0, 1000)]));
    }
}
