//! Bit-parallel truth tables.
//!
//! A function of `n` variables is stored as a bitset with `2^n` bits; variable
//! `i` is the bit with weight `2^i` of the row index. Operations are performed
//! 64 bits at a time, so a function of up to 20 variables fits in 128 KiB and
//! all Boolean operations run at memory speed.

use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};

/// Maximum number of variables the engine evaluates.
pub const MAX_VARS: u8 = 20;

/// A Boolean function of `n` variables as a packed truth table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthTable {
    n: u8,
    words: Vec<u64>,
}

impl TruthTable {
    /// All-zero function.
    #[must_use]
    pub fn new(n: u8) -> Self {
        debug_assert!(n <= MAX_VARS);
        let words = word_count(n);
        Self {
            n,
            words: vec![0; words],
        }
    }

    /// Number of variables.
    #[must_use]
    pub fn vars(&self) -> u8 {
        self.n
    }

    /// Number of rows (`2^n`).
    #[must_use]
    pub fn rows(&self) -> usize {
        rows(self.n)
    }

    /// Constant function.
    #[must_use]
    pub fn constant(n: u8, value: bool) -> Self {
        let mut table = Self::new(n);
        if value {
            table.words.fill(u64::MAX);
            mask_last_word(&mut table.words, n);
        }
        table
    }

    /// Function equal to variable `index`.
    #[must_use]
    pub fn var(n: u8, index: u8) -> Self {
        debug_assert!(index < n);
        let mut table = Self::new(n);
        let stride = 1usize << index;
        let block = stride * 2;
        let rows = table.rows();
        let mut row = stride;
        while row < rows {
            for offset in 0..stride {
                table.set(row + offset, true);
            }
            row += block;
        }
        table
    }

    /// Build a table from raw words (little-endian row order).
    #[must_use]
    pub fn from_words(n: u8, words: Vec<u64>) -> Self {
        debug_assert_eq!(words.len(), word_count(n));
        Self { n, words }
    }

    /// Raw words, little-endian row order.
    #[must_use]
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    /// Truth value of a row.
    #[must_use]
    pub fn get(&self, row: usize) -> bool {
        (self.words[row / 64] >> (row % 64)) & 1 != 0
    }

    /// Set the truth value of a row.
    pub fn set(&mut self, row: usize, value: bool) {
        let mask = 1u64 << (row % 64);
        if value {
            self.words[row / 64] |= mask;
        } else {
            self.words[row / 64] &= !mask;
        }
    }

    /// Number of satisfying assignments.
    #[must_use]
    pub fn count_ones(&self) -> u32 {
        self.words.iter().map(|word| word.count_ones()).sum()
    }

    /// True when the function is constant zero or one.
    #[must_use]
    pub fn is_constant(&self) -> bool {
        let mut first = self.words.first().copied().unwrap_or(0);
        if self.n == 0 {
            return true;
        }
        mask_last_word(core::slice::from_mut(&mut first), self.n);
        if first != 0 && first != tail_mask(self.n) {
            return false;
        }
        let is_one = first == tail_mask(self.n);
        self.words[1..]
            .iter()
            .all(|&word| if is_one { word == u64::MAX } else { word == 0 })
    }

    /// The constant value of a constant function.
    #[must_use]
    pub fn constant_value(&self) -> Option<bool> {
        if !self.is_constant() {
            return None;
        }
        Some(self.count_ones() > 0)
    }

    /// Bit mask of variables the function depends on.
    #[must_use]
    pub fn support(&self) -> u32 {
        if self.n == 0 {
            return 0;
        }
        let mut support = 0u32;
        let rows = self.rows();
        for index in 0..self.n {
            let stride = 1usize << index;
            let mut essential = false;
            let mut base = 0usize;
            'blocks: while base < rows {
                for offset in 0..stride {
                    if self.get(base + offset) != self.get(base + stride + offset) {
                        essential = true;
                        break 'blocks;
                    }
                }
                base += stride * 2;
            }
            if essential {
                support |= 1 << index;
            }
        }
        support
    }

    /// Bitwise NOT.
    #[must_use]
    pub fn not(&self) -> Self {
        let mut words: Vec<u64> = self.words.iter().map(|word| !word).collect();
        mask_last_word(&mut words, self.n);
        Self { n: self.n, words }
    }

    /// Bitwise AND.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        self.combine(other, |a, b| a & b)
    }

    /// Bitwise OR.
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        self.combine(other, |a, b| a | b)
    }

    /// Bitwise XOR.
    #[must_use]
    pub fn xor(&self, other: &Self) -> Self {
        self.combine(other, |a, b| a ^ b)
    }

    /// Fold a list of functions with AND.
    #[must_use]
    pub fn and_all(terms: &[Self]) -> Self {
        let mut result = terms[0].clone();
        for term in &terms[1..] {
            result = result.and(term);
        }
        result
    }

    /// Fold a list of functions with OR.
    #[must_use]
    pub fn or_all(terms: &[Self]) -> Self {
        let mut result = terms[0].clone();
        for term in &terms[1..] {
            result = result.or(term);
        }
        result
    }

    /// Fold a list of functions with XOR.
    #[must_use]
    pub fn xor_all(terms: &[Self]) -> Self {
        let mut result = terms[0].clone();
        for term in &terms[1..] {
            result = result.xor(term);
        }
        result
    }

    fn combine(&self, other: &Self, op: impl Fn(u64, u64) -> u64) -> Self {
        debug_assert_eq!(self.n, other.n);
        let mut words = Vec::with_capacity(self.words.len());
        for (left, right) in self.words.iter().zip(other.words.iter()) {
            words.push(op(*left, *right));
        }
        mask_last_word(&mut words, self.n);
        Self { n: self.n, words }
    }

    /// Project the function onto a subset of variables, in the given order.
    ///
    /// Every assignment of the new variables corresponds to the original
    /// assignment with the variables that are not kept set to zero.
    pub fn project(&self, keep: &[usize]) -> Self {
        let n = u8::try_from(keep.len()).unwrap_or(MAX_VARS);
        let mut result = Self::new(n);
        for row in 0..result.rows() {
            let mut original = 0usize;
            for (new_index, &old_index) in keep.iter().enumerate() {
                if (row >> new_index) & 1 != 0 {
                    original |= 1 << old_index;
                }
            }
            result.set(row, self.get(original));
        }
        result
    }

    /// Existentially project the function onto a subset of variables, in the
    /// given order. A row of the result is one when at least one original
    /// assignment that maps to it has value one.
    pub fn project_exists(&self, keep: &[usize]) -> Self {
        let n = u8::try_from(keep.len()).unwrap_or(MAX_VARS);
        let mut result = Self::new(n);
        for row in 0..self.rows() {
            if !self.get(row) {
                continue;
            }
            let mut new_row = 0usize;
            for (new_index, &old_index) in keep.iter().enumerate() {
                if (row >> old_index) & 1 != 0 {
                    new_row |= 1 << new_index;
                }
            }
            result.set(new_row, true);
        }
        result
    }

    /// The constant value of the function on the rows selected by `care`, if
    /// it has the same value on all of them.
    #[must_use]
    pub fn constant_on_care(&self, care: &Self) -> Option<bool> {
        let mut value = None;
        for row in 0..self.rows() {
            if !care.get(row) {
                continue;
            }
            let bit = self.get(row);
            match value {
                None => value = Some(bit),
                Some(previous) if previous != bit => return None,
                Some(_) => {}
            }
        }
        value
    }

    /// A hash of the function value, useful for deduplication.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for &word in &self.words {
            hash ^= word;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^ u64::from(self.n)
    }

    /// A stable textual representation of the function's value (rows in binary).
    #[must_use]
    pub fn bits_string(&self) -> alloc::string::String {
        use core::fmt::Write;
        let mut text = alloc::string::String::new();
        for row in (0..self.rows()).rev() {
            let _ = write!(text, "{}", u8::from(self.get(row)));
        }
        text
    }
}

fn rows(n: u8) -> usize {
    1usize << n
}

fn word_count(n: u8) -> usize {
    rows(n).div_ceil(64)
}

/// Mask of the bits used in the last word of an `n`-variable table.
fn tail_mask(n: u8) -> u64 {
    let bits = rows(n) % 64;
    if bits == 0 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    }
}

fn mask_last_word(words: &mut [u64], n: u8) {
    if let Some(last) = words.last_mut() {
        *last &= tail_mask(n);
    }
}

/// Validate that a function has the expected number of variables.
pub fn same_vars(left: &TruthTable, right: &TruthTable) -> Result<()> {
    if left.n != right.n {
        return Err(Error::internal("truth tables with different arity"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_have_expected_patterns() {
        let x = TruthTable::var(2, 0);
        assert_eq!(x.words(), &[0b1010]);
        let y = TruthTable::var(2, 1);
        assert_eq!(y.words(), &[0b1100]);
    }

    #[test]
    fn boolean_operations() {
        let x = TruthTable::var(2, 0);
        let y = TruthTable::var(2, 1);
        assert_eq!(x.and(&y).count_ones(), 1);
        assert_eq!(x.or(&y).count_ones(), 3);
        assert_eq!(x.xor(&y).count_ones(), 2);
        assert_eq!(x.not().count_ones(), 2);
    }

    #[test]
    fn constants_are_constant() {
        assert!(TruthTable::constant(3, false).is_constant());
        assert!(TruthTable::constant(3, true).is_constant());
        assert_eq!(TruthTable::constant(5, true).constant_value(), Some(true));
        assert!(!TruthTable::var(3, 2).is_constant());
    }

    #[test]
    fn support_is_exact() {
        let x = TruthTable::var(3, 0);
        let z = TruthTable::var(3, 2);
        let f = x.and(&z);
        assert_eq!(f.support(), 0b101);
        assert_eq!(TruthTable::constant(3, true).support(), 0);
    }

    #[test]
    fn projection_drops_unused_variables() {
        let x = TruthTable::var(3, 0);
        let z = TruthTable::var(3, 2);
        let f = x.and(&z);
        let projected = f.project(&[0, 2]);
        assert_eq!(projected.vars(), 2);
        assert_eq!(projected.count_ones(), 1);
        assert_eq!(projected.words()[0], 0b1000);
    }

    #[test]
    fn row_access_matches_words() {
        let table = TruthTable::from_words(2, vec![0b1010]);
        assert!(table.get(1));
        assert!(!table.get(0));
        assert!(table.get(3));
    }
}
