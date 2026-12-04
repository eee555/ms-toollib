//! 位集合与因子位抽象。
//!
//! 对应 doms C++ 中的 `Bits`、`set_bit`、`test_bit`、`bit_count` 与 `FactorOps`。

pub(super) const INLINE_WORDS: usize = 6;

/// 小对象优化的位集合：标准局面最多 6 个 word，避免大量堆分配。
#[derive(Clone)]
pub(super) struct Bits {
    len: usize,
    inline: [u64; INLINE_WORDS],
    heap: Option<Box<[u64]>>,
}

impl Bits {
    pub(super) fn new(len: usize) -> Bits {
        let heap = if len > INLINE_WORDS {
            Some(vec![0u64; len].into_boxed_slice())
        } else {
            None
        };
        Bits {
            len,
            inline: [0u64; INLINE_WORDS],
            heap,
        }
    }

    #[inline]
    pub(super) fn data(&self) -> &[u64] {
        match &self.heap {
            Some(heap) => heap,
            None => &self.inline[..self.len],
        }
    }

    #[inline]
    fn data_mut(&mut self) -> &mut [u64] {
        match &mut self.heap {
            Some(heap) => heap,
            None => &mut self.inline[..self.len],
        }
    }
}

impl PartialEq for Bits {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.data() == other.data()
    }
}

impl Eq for Bits {}

/// 因子位集合的公共接口，`u64` 与 `Bits` 两种实现共享同一套 DP。
pub(super) trait FactorBits: Clone + PartialEq {
    fn zero(words: usize) -> Self;
    fn set(&mut self, position: usize);
    /// 保留以对照 `FactorOps`；当前仅调试用途。
    #[allow(dead_code)]
    fn count(&self) -> i32;
    fn count_new_and(member: &Self, old: &Self, filter: &Self) -> i32;
    fn add(&mut self, member: &Self);
    fn retain(&mut self, active: &Self);
    fn test(&self, position: usize) -> bool;
    /// 保留以对照 `FactorOps`；当前仅调试用途。
    #[allow(dead_code)]
    fn clear(&mut self, position: usize);
    fn hash_append(&self, hash: u64) -> u64;
    fn penalty_at_most(candidate: &Self, other: &Self, base_mask: &Self, allowance: i32) -> bool;
    fn hit_counts(&self, base_mask: &Self) -> (i32, i32);
}

impl FactorBits for u64 {
    #[inline]
    fn zero(_words: usize) -> u64 {
        0
    }
    #[inline]
    fn set(&mut self, position: usize) {
        *self |= 1u64 << position;
    }
    #[inline]
    fn count(&self) -> i32 {
        self.count_ones() as i32
    }
    #[inline]
    fn count_new_and(member: &u64, old: &u64, filter: &u64) -> i32 {
        (member & !old & filter).count_ones() as i32
    }
    #[inline]
    fn add(&mut self, member: &u64) {
        *self |= member;
    }
    #[inline]
    fn retain(&mut self, active: &u64) {
        *self &= active;
    }
    #[inline]
    fn test(&self, position: usize) -> bool {
        (self >> position) & 1 != 0
    }
    #[inline]
    fn clear(&mut self, position: usize) {
        *self &= !(1u64 << position);
    }
    #[inline]
    fn hash_append(&self, hash: u64) -> u64 {
        hash_combine(hash, *self)
    }
    #[inline]
    fn penalty_at_most(candidate: &u64, other: &u64, base_mask: &u64, allowance: i32) -> bool {
        let candidate_good = candidate ^ base_mask;
        let other_good = other ^ base_mask;
        (other_good & !candidate_good).count_ones() as i32 <= allowance
    }
    #[inline]
    fn hit_counts(&self, base_mask: &u64) -> (i32, i32) {
        (
            (self & base_mask).count_ones() as i32,
            self.count_ones() as i32,
        )
    }
}

impl FactorBits for Bits {
    fn zero(words: usize) -> Bits {
        Bits::new(words)
    }
    fn set(&mut self, position: usize) {
        self.data_mut()[position / 64] |= 1u64 << (position % 64);
    }
    fn count(&self) -> i32 {
        self.data().iter().map(|w| w.count_ones() as i32).sum()
    }
    fn count_new_and(member: &Bits, old: &Bits, filter: &Bits) -> i32 {
        member
            .data()
            .iter()
            .zip(old.data())
            .zip(filter.data())
            .map(|((m, o), f)| (m & !o & f).count_ones() as i32)
            .sum()
    }
    fn add(&mut self, member: &Bits) {
        for (target, &value) in self.data_mut().iter_mut().zip(member.data()) {
            *target |= value;
        }
    }
    fn retain(&mut self, active: &Bits) {
        for (target, &value) in self.data_mut().iter_mut().zip(active.data()) {
            *target &= value;
        }
    }
    fn test(&self, position: usize) -> bool {
        (self.data()[position / 64] >> (position % 64)) & 1 != 0
    }
    fn clear(&mut self, position: usize) {
        self.data_mut()[position / 64] &= !(1u64 << (position % 64));
    }
    fn hash_append(&self, mut hash: u64) -> u64 {
        for &word in self.data() {
            hash = hash_combine(hash, word);
        }
        hash
    }
    fn penalty_at_most(candidate: &Bits, other: &Bits, base_mask: &Bits, allowance: i32) -> bool {
        let mut penalty = 0i32;
        for ((&candidate, &other), &base) in candidate
            .data()
            .iter()
            .zip(other.data())
            .zip(base_mask.data())
        {
            let candidate_good = candidate ^ base;
            let other_good = other ^ base;
            penalty += (other_good & !candidate_good).count_ones() as i32;
            if penalty > allowance {
                return false;
            }
        }
        true
    }
    fn hit_counts(&self, base_mask: &Bits) -> (i32, i32) {
        let mut base_hits = 0i32;
        let mut total_hits = 0i32;
        for (&hits, &base) in self.data().iter().zip(base_mask.data()) {
            base_hits += (hits & base).count_ones() as i32;
            total_hits += hits.count_ones() as i32;
        }
        (base_hits, total_hits)
    }
}

#[derive(Clone)]
pub(super) struct FactorState<F: FactorBits> {
    pub(super) connectivity_id: u32,
    pub(super) hits: F,
}

impl<F: FactorBits> PartialEq for FactorState<F> {
    fn eq(&self, other: &Self) -> bool {
        self.connectivity_id == other.connectivity_id && self.hits == other.hits
    }
}

impl<F: FactorBits> Eq for FactorState<F> {}

/// splitmix 风格的哈希混合，与 C++ 的 `hash_combine` 同构。
#[inline]
pub(super) fn hash_combine(seed: u64, mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    seed ^ value
        .wrapping_add(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(seed << 6)
        .wrapping_add(seed >> 2)
}

/// 状态哈希：连通性 ID 作为前缀，再追加因子命中位。
#[inline]
pub(super) fn state_hash<F: FactorBits>(connectivity_id: u32, hits: &F) -> u64 {
    hits.hash_append(hash_combine(0, connectivity_id as u64))
}
