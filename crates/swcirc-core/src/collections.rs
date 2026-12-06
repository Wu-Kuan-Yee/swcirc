//! Small deterministic hash table used by the synthesis search.
//!
//! The standard library is not available on every target the engine supports,
//! so this module provides the one container the hot search loop needs: an
//! open-addressing map from a slice of `u64` truth-table fingerprints to a
//! value. It is deliberately minimal and deterministic.

use alloc::vec;
use alloc::vec::Vec;

/// FNV-1a hash of a slice of words, seeded so the empty slice is non-zero.
#[must_use]
pub fn hash_slice(words: &[u64]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ (words.len() as u64);
    for &word in words {
        hash ^= word;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

const EMPTY: u32 = u32::MAX;

/// Open-addressing hash map with `Vec<u64>` keys.
pub struct WordKeyMap<V> {
    slots: Vec<u32>,
    entries: Vec<Entry<V>>,
    shift: u32,
}

struct Entry<V> {
    key: Vec<u64>,
    value: V,
}

impl<V> WordKeyMap<V> {
    /// Create a map with space for roughly `capacity` entries.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.max(16).next_power_of_two();
        let shift = 64 - capacity.trailing_zeros();
        Self {
            slots: vec![EMPTY; capacity],
            entries: Vec::with_capacity(capacity),
            shift,
        }
    }

    /// Number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no entry is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Look up a key.
    pub fn get(&self, key: &[u64]) -> Option<&V> {
        let mut index = (hash_slice(key) >> self.shift) as usize;
        loop {
            let slot = self.slots[index];
            if slot == EMPTY {
                return None;
            }
            let entry = &self.entries[slot as usize];
            if entry.key == key {
                return Some(&entry.value);
            }
            index = (index + 1) & (self.slots.len() - 1);
        }
    }

    /// Insert a key/value pair if the key is not present.
    ///
    /// Returns `true` when the key was inserted, `false` when it already
    /// existed (the old value is kept).
    pub fn insert(&mut self, key: Vec<u64>, value: V) -> bool {
        if self.entries.len() * 10 >= self.slots.len() * 7 {
            self.grow();
        }
        let mut index = (hash_slice(&key) >> self.shift) as usize;
        loop {
            let slot = self.slots[index];
            if slot == EMPTY {
                let entry_index = u32::try_from(self.entries.len()).unwrap_or(u32::MAX);
                self.entries.push(Entry { key, value });
                self.slots[index] = entry_index;
                return true;
            }
            if self.entries[slot as usize].key == key {
                return false;
            }
            index = (index + 1) & (self.slots.len() - 1);
        }
    }

    fn grow(&mut self) {
        let new_capacity = self.slots.len() * 2;
        self.slots = vec![EMPTY; new_capacity];
        self.shift = 64 - new_capacity.trailing_zeros();
        for (entry_index, entry) in self.entries.iter().enumerate() {
            let mut index = (hash_slice(&entry.key) >> self.shift) as usize;
            while self.slots[index] != EMPTY {
                index = (index + 1) & (new_capacity - 1);
            }
            self.slots[index] = u32::try_from(entry_index).unwrap_or(u32::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_lookup() {
        let mut map = WordKeyMap::<u32>::with_capacity(4);
        assert!(map.insert(vec![1, 2, 3], 7));
        assert!(!map.insert(vec![1, 2, 3], 9));
        assert_eq!(map.get(&[1, 2, 3]), Some(&7));
        assert_eq!(map.get(&[1, 2]), None);
        for index in 0..100 {
            assert!(map.insert(vec![u64::from(index), 5], index));
        }
        assert_eq!(map.len(), 101);
        for index in 0..100 {
            assert_eq!(map.get(&[u64::from(index), 5]), Some(&index));
        }
    }
}
