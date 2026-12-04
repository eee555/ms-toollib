//! 连通性签名池与稠密因子表。
//!
//! 对应 doms C++ 的 `ConnectivityPool` 与 `FactorTable`。

use super::bits::{hash_combine, state_hash, FactorBits, FactorState};

const EMPTY_SLOT: u32 = u32::MAX;

fn words_hash(words: &[u64]) -> u64 {
    let mut hash = words.len() as u64;
    for &word in words {
        hash = hash_combine(hash, word);
    }
    hash
}

struct Entry {
    offset: usize,
    length: usize,
    hash: u64,
}

/// 把每层的连通性签名合并成 32 位 ID。
pub(super) struct ConnectivityPool {
    slots: Vec<u32>,
    entries: Vec<Entry>,
    words: Vec<u64>,
}

impl ConnectivityPool {
    pub(super) fn new() -> ConnectivityPool {
        let mut pool = ConnectivityPool {
            slots: Vec::new(),
            entries: Vec::new(),
            words: Vec::new(),
        };
        pool.reset(0);
        pool
    }

    pub(super) fn reset(&mut self, reserve_count: usize) {
        self.entries.clear();
        self.entries.reserve(reserve_count);
        self.words.clear();
        let capacity = Self::capacity_for(reserve_count);
        self.slots = vec![EMPTY_SLOT; capacity];
        self.intern(&[]);
    }

    fn capacity_for(count: usize) -> usize {
        let mut capacity = 16usize;
        while capacity / 2 < count {
            capacity *= 2;
        }
        capacity
    }

    fn rehash(&mut self, capacity: usize) {
        let mut slots = vec![EMPTY_SLOT; capacity];
        let mask = capacity - 1;
        for (id, entry) in self.entries.iter().enumerate() {
            let mut slot = (entry.hash as usize) & mask;
            while slots[slot] != EMPTY_SLOT {
                slot = (slot + 1) & mask;
            }
            slots[slot] = id as u32;
        }
        self.slots = slots;
    }

    pub(super) fn intern(&mut self, signature: &[u64]) -> u32 {
        let hash = words_hash(signature);
        let mask = self.slots.len() - 1;
        let mut slot = (hash as usize) & mask;
        loop {
            let id = self.slots[slot];
            if id == EMPTY_SLOT {
                break;
            }
            let entry = &self.entries[id as usize];
            if entry.hash == hash
                && entry.length == signature.len()
                && self.words[entry.offset..entry.offset + entry.length] == *signature
            {
                return id;
            }
            slot = (slot + 1) & mask;
        }
        if self.entries.len() + 1 > self.slots.len() / 2 {
            self.rehash(Self::capacity_for(self.entries.len() + 1));
            let mask = self.slots.len() - 1;
            slot = (hash as usize) & mask;
            while self.slots[slot] != EMPTY_SLOT {
                slot = (slot + 1) & mask;
            }
        }
        let id = self.entries.len() as u32;
        let offset = self.words.len();
        self.words.extend_from_slice(signature);
        self.entries.push(Entry {
            offset,
            length: signature.len(),
            hash,
        });
        self.slots[slot] = id;
        id
    }

    #[inline]
    pub(super) fn get(&self, id: u32) -> &[u64] {
        let entry = &self.entries[id as usize];
        &self.words[entry.offset..entry.offset + entry.length]
    }

    #[inline]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn swap(&mut self, other: &mut ConnectivityPool) {
        std::mem::swap(&mut self.slots, &mut other.slots);
        std::mem::swap(&mut self.entries, &mut other.entries);
        std::mem::swap(&mut self.words, &mut other.words);
    }
}

const EMPTY: u32 = u32::MAX;
const DELETED: u32 = u32::MAX - 1;

/// 稠密存储 + 紧凑开放寻址索引的 DP 表。
pub(super) struct FactorTable<F: FactorBits> {
    pub(super) entries: Vec<(FactorState<F>, i32)>,
    pub(super) alive: Vec<bool>,
    slots: Vec<u32>,
    live_size: usize,
    used_slots: usize,
    deleted_slots: usize,
}

impl<F: FactorBits> FactorTable<F> {
    pub(super) fn new() -> FactorTable<F> {
        FactorTable {
            entries: Vec::new(),
            alive: Vec::new(),
            slots: Vec::new(),
            live_size: 0,
            used_slots: 0,
            deleted_slots: 0,
        }
    }

    pub(super) fn live_len(&self) -> usize {
        self.live_size
    }

    pub(super) fn release_lookup_index(&mut self) {
        self.slots = Vec::new();
        self.used_slots = 0;
        self.deleted_slots = 0;
    }

    pub(super) fn clear_for_reuse(&mut self) {
        self.entries.clear();
        self.alive.clear();
        self.live_size = 0;
        self.release_lookup_index();
    }

    pub(super) fn reserve(&mut self, count: usize) {
        self.entries.reserve(count);
        self.alive.reserve(count);
        let mut capacity = 8usize;
        while capacity - capacity / 4 < count {
            capacity *= 2;
        }
        if capacity > self.slots.len() {
            self.rehash(capacity);
        }
    }

    fn rehash(&mut self, capacity: usize) {
        let mut slots = vec![EMPTY; capacity];
        let mask = capacity - 1;
        for (index, entry) in self.entries.iter().enumerate() {
            if !self.alive[index] {
                continue;
            }
            let hash = state_hash(entry.0.connectivity_id, &entry.0.hits);
            let mut slot = (hash as usize) & mask;
            while slots[slot] != EMPTY {
                slot = (slot + 1) & mask;
            }
            slots[slot] = index as u32;
        }
        self.slots = slots;
        self.used_slots = self.live_size;
        self.deleted_slots = 0;
    }

    fn ensure_insert_capacity(&mut self) {
        if self.slots.is_empty() {
            self.reserve(self.live_size + 1);
        } else if (self.used_slots + 1) * 4 > self.slots.len() * 3 {
            let capacity = self.slots.len() * 2;
            self.rehash(capacity);
        }
    }

    pub(super) fn find(&self, state: &FactorState<F>) -> Option<usize> {
        if self.slots.is_empty() {
            for (index, entry) in self.entries.iter().enumerate() {
                if self.alive[index] && entry.0 == *state {
                    return Some(index);
                }
            }
            return None;
        }
        let hash = state_hash(state.connectivity_id, &state.hits);
        let mask = self.slots.len() - 1;
        let mut slot = (hash as usize) & mask;
        loop {
            let entry = self.slots[slot];
            if entry == EMPTY {
                return None;
            }
            if entry != DELETED
                && self.alive[entry as usize]
                && self.entries[entry as usize].0 == *state
            {
                return Some(entry as usize);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// 返回 (条目下标, 是否新建)。命中已有状态时，调用方决定是否更新代价。
    pub(super) fn find_or_emplace(
        &mut self,
        state: FactorState<F>,
        hash: u64,
        cost: i32,
    ) -> (usize, bool) {
        if self.slots.is_empty() {
            self.reserve(self.live_size + 1);
        }
        self.ensure_insert_capacity();
        let mask = self.slots.len() - 1;
        let mut slot = (hash as usize) & mask;
        let mut first_deleted = usize::MAX;
        loop {
            let entry = self.slots[slot];
            if entry == EMPTY {
                if first_deleted != usize::MAX {
                    slot = first_deleted;
                    self.deleted_slots -= 1;
                } else {
                    self.used_slots += 1;
                }
                let index = self.entries.len();
                self.entries.push((state, cost));
                self.alive.push(true);
                self.slots[slot] = index as u32;
                self.live_size += 1;
                return (index, true);
            }
            if entry == DELETED {
                if first_deleted == usize::MAX {
                    first_deleted = slot;
                }
            } else if self.alive[entry as usize] && self.entries[entry as usize].0 == state {
                return (entry as usize, false);
            }
            slot = (slot + 1) & mask;
        }
    }

    pub(super) fn erase(&mut self, index: usize) {
        if index >= self.entries.len() || !self.alive[index] {
            return;
        }
        if !self.slots.is_empty() {
            let hash = state_hash(
                self.entries[index].0.connectivity_id,
                &self.entries[index].0.hits,
            );
            let mask = self.slots.len() - 1;
            let mut slot = (hash as usize) & mask;
            loop {
                let entry = self.slots[slot];
                if entry == EMPTY {
                    break;
                }
                if entry == index as u32 {
                    self.slots[slot] = DELETED;
                    self.deleted_slots += 1;
                    break;
                }
                slot = (slot + 1) & mask;
            }
        }
        self.alive[index] = false;
        self.live_size -= 1;
        // 宽因子状态的堆缓冲立即释放。
        self.entries[index].0.hits = F::zero(0);
    }

    pub(super) fn swap(&mut self, other: &mut FactorTable<F>) {
        std::mem::swap(&mut self.entries, &mut other.entries);
        std::mem::swap(&mut self.alive, &mut other.alive);
        std::mem::swap(&mut self.slots, &mut other.slots);
        std::mem::swap(&mut self.live_size, &mut other.live_size);
        std::mem::swap(&mut self.used_slots, &mut other.used_slots);
        std::mem::swap(&mut self.deleted_slots, &mut other.deleted_slots);
    }
}
