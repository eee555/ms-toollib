//! 支配剪枝：同签名精确支配、跨签名粗化支配与代价补偿支配。
//!
//! 对应 doms C++ 的 `prune_dominated`。这里不使用任何比较预算，所有可证明被
//! 支配的状态都会被删除。

use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::HashMap;

use super::bits::{hash_combine, FactorBits};
use super::connectivity::{
    connectivity_coarsens, connectivity_exact_quotient, connectivity_merge_penalty,
};
use super::table::{ConnectivityPool, FactorTable};

#[derive(Clone, Copy, Default)]
struct CachedItem {
    entry: u32,
    key: u64,
    quasi: i32,
    cost: i32,
    base_hits: i32,
    flag_hits: i32,
}

#[inline]
fn key_before(a: &CachedItem, b: &CachedItem) -> bool {
    a.key < b.key
        || (a.key == b.key && a.base_hits + a.flag_hits > b.base_hits + b.flag_hits)
}

fn cached_order(a: &CachedItem, b: &CachedItem) -> Ordering {
    match a.key.cmp(&b.key) {
        Ordering::Less => Ordering::Less,
        Ordering::Greater => Ordering::Greater,
        Ordering::Equal => (b.base_hits + b.flag_hits).cmp(&(a.base_hits + a.flag_hits)),
    }
}

fn dominance_primary_key(cost: i32, base_hits: i32) -> u64 {
    let high = (cost + base_hits) as u32 ^ 0x8000_0000;
    let low = cost as u32 ^ 0x8000_0000;
    ((high as u64) << 32) | low as u64
}

fn dominates<F: FactorBits>(
    candidate: &CachedItem,
    target: &CachedItem,
    table: &FactorTable<F>,
    base_mask: &F,
) -> bool {
    let allowance = target.cost - candidate.cost;
    if allowance < 0 {
        return false;
    }
    let lower_bound = (target.flag_hits - candidate.flag_hits).max(0)
        + (candidate.base_hits - target.base_hits).max(0);
    if lower_bound > allowance {
        return false;
    }
    let candidate_hits = &table.entries[candidate.entry as usize].0.hits;
    let target_hits = &table.entries[target.entry as usize].0.hits;
    F::penalty_at_most(candidate_hits, target_hits, base_mask, allowance)
}

struct Bucket {
    id_offset: usize,
    id_total: usize,
    id_cursor: usize,
    state_total: usize,
    cached_offset: usize,
    cached_cursor: usize,
    pair_index: Vec<i32>,
    pair_postings: Vec<Vec<u32>>,
}

impl Bucket {
    fn new() -> Bucket {
        Bucket {
            id_offset: 0,
            id_total: 0,
            id_cursor: 0,
            state_total: 0,
            cached_offset: 0,
            cached_cursor: 0,
            pair_index: Vec::new(),
            pair_postings: Vec::new(),
        }
    }
}

fn refresh_targets(
    live_targets: &mut Vec<u32>,
    cross_dominated: &[bool],
    cached: &[CachedItem],
) -> (i32, i32) {
    let mut maximum_cost = i32::MIN;
    let mut maximum_quasi = i32::MIN;
    let mut kept = 0usize;
    for i in 0..live_targets.len() {
        let target = live_targets[i] as usize;
        if cross_dominated[target] {
            continue;
        }
        live_targets[kept] = live_targets[i];
        kept += 1;
        maximum_cost = maximum_cost.max(cached[target].cost);
        maximum_quasi = maximum_quasi.max(cached[target].quasi);
    }
    live_targets.truncate(kept);
    (maximum_cost, maximum_quasi)
}

pub(super) fn prune_dominated<F: FactorBits>(
    table: &mut FactorTable<F>,
    base_mask: &F,
    connectivity_pool: &ConnectivityPool,
    signature_words: usize,
) -> usize {
    if table.live_len() < 2 {
        return 0;
    }
    let connectivity_count = connectivity_pool.len();

    let mut state_counts = vec![0usize; connectivity_count];
    for (index, entry) in table.entries.iter().enumerate() {
        if table.alive[index] {
            state_counts[entry.0.connectivity_id as usize] += 1;
        }
    }

    // 1. 按未来可达并集分桶。
    let mut bucket_index = vec![usize::MAX; connectivity_count];
    let mut buckets: Vec<Bucket> = Vec::new();
    if signature_words == 1 {
        let mut capacity = 8usize;
        while capacity / 2 < connectivity_count {
            capacity *= 2;
        }
        let mut word_slots = vec![usize::MAX; capacity];
        let mut bucket_words: Vec<u64> = Vec::new();
        let mask = capacity - 1;
        for id in 0..connectivity_count {
            if state_counts[id] == 0 {
                continue;
            }
            let mut combined = 0u64;
            for &component in connectivity_pool.get(id as u32) {
                combined |= component;
            }
            let mut slot = (hash_combine(0, combined) as usize) & mask;
            while word_slots[slot] != usize::MAX && bucket_words[word_slots[slot]] != combined {
                slot = (slot + 1) & mask;
            }
            let bucket = if word_slots[slot] == usize::MAX {
                let id = buckets.len();
                bucket_words.push(combined);
                word_slots[slot] = id;
                buckets.push(Bucket::new());
                id
            } else {
                word_slots[slot]
            };
            bucket_index[id] = bucket;
            buckets[bucket].id_total += 1;
            buckets[bucket].state_total += state_counts[id];
        }
    } else {
        let mut bucket_by_union: HashMap<Vec<u64>, usize> = HashMap::new();
        for id in 0..connectivity_count {
            if state_counts[id] == 0 {
                continue;
            }
            let signature = connectivity_pool.get(id as u32);
            let mut combined = vec![0u64; signature_words];
            let mut offset = 0usize;
            while offset < signature.len() {
                for word in 0..signature_words {
                    combined[word] |= signature[offset + word];
                }
                offset += signature_words;
            }
            let bucket = match bucket_by_union.entry(combined) {
                Entry::Occupied(entry) => *entry.get(),
                Entry::Vacant(entry) => {
                    let id = buckets.len();
                    buckets.push(Bucket::new());
                    entry.insert(id);
                    id
                }
            };
            bucket_index[id] = bucket;
            buckets[bucket].id_total += 1;
            buckets[bucket].state_total += state_counts[id];
        }
    }

    let mut id_running = 0usize;
    let mut cached_running = 0usize;
    for bucket in &mut buckets {
        bucket.id_offset = id_running;
        id_running += bucket.id_total;
        bucket.id_cursor = 0;
        bucket.cached_offset = cached_running;
        cached_running += bucket.state_total;
        bucket.cached_cursor = 0;
    }
    let mut bucket_ids = vec![0u32; id_running];
    let mut cached = vec![CachedItem::default(); cached_running];
    for id in 0..connectivity_count {
        if state_counts[id] == 0 {
            continue;
        }
        let bucket = bucket_index[id];
        let slot = buckets[bucket].id_offset + buckets[bucket].id_cursor;
        bucket_ids[slot] = id as u32;
        buckets[bucket].id_cursor += 1;
    }
    for index in 0..table.entries.len() {
        if !table.alive[index] {
            continue;
        }
        let (state, cost) = &table.entries[index];
        let bucket = bucket_index[state.connectivity_id as usize];
        let (base_hits, total_hits) = state.hits.hit_counts(base_mask);
        let flag_hits = total_hits - base_hits;
        let slot = buckets[bucket].cached_offset + buckets[bucket].cached_cursor;
        cached[slot] = CachedItem {
            entry: index as u32,
            key: dominance_primary_key(*cost, base_hits),
            quasi: *cost + base_hits - flag_hits,
            cost: *cost,
            base_hits,
            flag_hits,
        };
        buckets[bucket].cached_cursor += 1;
    }
    for bucket in &buckets {
        cached[bucket.cached_offset..bucket.cached_offset + bucket.state_total]
            .sort_unstable_by(cached_order);
    }

    // 单 word 签名的成对索引：一条细分量里的任意两个未来位置必然同属某个粗分量。
    if signature_words == 1 {
        for b in 0..buckets.len() {
            if buckets[b].id_total < 64 {
                continue;
            }
            let id_offset = buckets[b].id_offset;
            let id_total = buckets[b].id_total;
            let mut pair_index = vec![-1i32; 4096];
            let mut pair_postings: Vec<Vec<u32>> = Vec::new();
            for k in 0..id_total {
                let id = bucket_ids[id_offset + k];
                for &component in connectivity_pool.get(id) {
                    let mut outer = component;
                    while outer != 0 {
                        let a = outer.trailing_zeros() as usize;
                        let mut inner = outer & (outer - 1);
                        while inner != 0 {
                            let b = inner.trailing_zeros() as usize;
                            inner &= inner - 1;
                            let index = &mut pair_index[(a << 6) | b];
                            if *index < 0 {
                                *index = pair_postings.len() as i32;
                                pair_postings.push(Vec::new());
                            }
                            pair_postings[*index as usize].push(id);
                        }
                        outer &= outer - 1;
                    }
                }
            }
            for posting in &mut pair_postings {
                posting.sort_unstable();
                posting.dedup();
            }
            buckets[b].pair_index = pair_index;
            buckets[b].pair_postings = pair_postings;
        }
    }

    // 2. 同签名精确支配。
    let mut survivor_storage = vec![0u32; cached_running];
    let mut survivor_start = vec![0usize; connectivity_count];
    let mut survivor_len = vec![0usize; connectivity_count];
    let mut offset = 0usize;
    for id in 0..connectivity_count {
        survivor_start[id] = offset;
        offset += state_counts[id];
    }
    let mut minimum_quasi = vec![i32::MAX; connectivity_count];
    let mut maximum_quasi = vec![i32::MIN; connectivity_count];
    let mut minimum_cost = vec![i32::MAX; connectivity_count];
    let mut exact_dominated = vec![false; cached_running];
    let mut cross_dominated = vec![false; cached_running];

    for bucket in &buckets {
        for cached_index in bucket.cached_offset..bucket.cached_offset + bucket.state_total {
            let id = table.entries[cached[cached_index].entry as usize]
                .0
                .connectivity_id as usize;
            let start = survivor_start[id];
            let len = survivor_len[id];
            let mut dominated = false;
            for k in 0..len {
                let prior = survivor_storage[start + k] as usize;
                if dominates(&cached[prior], &cached[cached_index], table, base_mask) {
                    dominated = true;
                    break;
                }
            }
            exact_dominated[cached_index] = dominated;
            if !dominated {
                survivor_storage[start + len] = cached_index as u32;
                survivor_len[id] = len + 1;
                minimum_quasi[id] = minimum_quasi[id].min(cached[cached_index].quasi);
                maximum_quasi[id] = maximum_quasi[id].max(cached[cached_index].quasi);
                minimum_cost[id] = minimum_cost[id].min(cached[cached_index].cost);
            }
        }
    }

    // 3. 分量数量与人口，用于便宜的粗化可行性过滤。
    let mut component_counts = vec![0usize; connectivity_count];
    let mut population_offsets = vec![0usize; connectivity_count + 1];
    for id in 0..connectivity_count {
        if survivor_len[id] > 0 {
            component_counts[id] = connectivity_pool.get(id as u32).len() / signature_words;
        }
        population_offsets[id + 1] = population_offsets[id] + component_counts[id];
    }
    let mut component_populations = vec![0i32; population_offsets[connectivity_count]];
    let mut minimum_component_population = vec![i32::MAX; connectivity_count];
    let mut maximum_component_population = vec![0i32; connectivity_count];
    for id in 0..connectivity_count {
        if survivor_len[id] == 0 {
            continue;
        }
        let signature = connectivity_pool.get(id as u32);
        let mut population_index = population_offsets[id];
        let mut offset = 0usize;
        while offset < signature.len() {
            let mut population = 0i32;
            for word in 0..signature_words {
                population += signature[offset + word].count_ones() as i32;
            }
            minimum_component_population[id] = minimum_component_population[id].min(population);
            maximum_component_population[id] = maximum_component_population[id].max(population);
            component_populations[population_index] = population;
            population_index += 1;
            offset += signature_words;
        }
        component_populations[population_offsets[id]..population_offsets[id + 1]]
            .sort_unstable();
    }

    // 4. 前向粗化支配。
    let mut coarser: Vec<u32> = Vec::new();
    for fine_id in 0..connectivity_count {
        if survivor_len[fine_id] == 0 {
            continue;
        }
        let bucket = bucket_index[fine_id];
        let id_offset = buckets[bucket].id_offset;
        let id_total = buckets[bucket].id_total;
        let mut posting: Option<usize> = None;
        let mut candidate_count = id_total;
        if !buckets[bucket].pair_postings.is_empty() {
            for &component in connectivity_pool.get(fine_id as u32) {
                let mut outer = component;
                while outer != 0 {
                    let a = outer.trailing_zeros() as usize;
                    let mut inner = outer & (outer - 1);
                    while inner != 0 {
                        let b = inner.trailing_zeros() as usize;
                        inner &= inner - 1;
                        let index = buckets[bucket].pair_index[(a << 6) | b];
                        if index >= 0 {
                            let len = buckets[bucket].pair_postings[index as usize].len();
                            if len < candidate_count {
                                candidate_count = len;
                                posting = Some(index as usize);
                            }
                        }
                    }
                    outer &= outer - 1;
                }
            }
        }
        coarser.clear();
        for k in 0..candidate_count {
            let coarse_id = if let Some(index) = posting {
                buckets[bucket].pair_postings[index][k] as usize
            } else {
                bucket_ids[id_offset + k] as usize
            };
            if coarse_id == fine_id || survivor_len[coarse_id] == 0 {
                continue;
            }
            if component_counts[coarse_id] > component_counts[fine_id]
                || maximum_component_population[fine_id]
                    > maximum_component_population[coarse_id]
                || minimum_component_population[fine_id]
                    > minimum_component_population[coarse_id]
            {
                continue;
            }
            let mut population_matching_possible = true;
            for component in 0..component_counts[coarse_id] {
                if component_populations[population_offsets[fine_id] + component]
                    > component_populations[population_offsets[coarse_id] + component]
                {
                    population_matching_possible = false;
                    break;
                }
            }
            if !population_matching_possible {
                continue;
            }
            let fine_start = survivor_start[fine_id];
            let fine_last = survivor_storage[fine_start + survivor_len[fine_id] - 1] as usize;
            let coarse_first = survivor_storage[survivor_start[coarse_id]] as usize;
            if key_before(&cached[fine_last], &cached[coarse_first]) {
                continue;
            }
            if minimum_quasi[coarse_id] > maximum_quasi[fine_id] {
                continue;
            }
            let relation = if component_counts[coarse_id] == 1 {
                true
            } else {
                connectivity_coarsens(
                    connectivity_pool.get(coarse_id as u32),
                    connectivity_pool.get(fine_id as u32),
                    signature_words,
                )
            };
            if relation {
                coarser.push(coarse_id as u32);
            }
        }
        if coarser.is_empty() {
            continue;
        }
        let mut best = 0usize;
        for k in 1..coarser.len() {
            let a = coarser[k] as usize;
            let b = coarser[best] as usize;
            if (minimum_quasi[a], minimum_cost[a]) < (minimum_quasi[b], minimum_cost[b]) {
                best = k;
            }
        }
        coarser.swap(0, best);
        let fine_start = survivor_start[fine_id];
        for k in 0..survivor_len[fine_id] {
            let cached_index = survivor_storage[fine_start + k] as usize;
            let mut dominated = false;
            for &coarse_id in &coarser {
                let coarse_id = coarse_id as usize;
                let coarse_start = survivor_start[coarse_id];
                for j in 0..survivor_len[coarse_id] {
                    let prior = survivor_storage[coarse_start + j] as usize;
                    if key_before(&cached[cached_index], &cached[prior]) {
                        break;
                    }
                    if dominates(&cached[prior], &cached[cached_index], table, base_mask) {
                        dominated = true;
                        break;
                    }
                }
                if dominated {
                    break;
                }
            }
            cross_dominated[cached_index] = dominated;
        }
    }

    // 5. 代价补偿的后向支配。
    for target_id in 0..connectivity_count {
        if survivor_len[target_id] == 0 {
            continue;
        }
        let target_start = survivor_start[target_id];
        let mut live_targets: Vec<u32> =
            survivor_storage[target_start..target_start + survivor_len[target_id]].to_vec();
        let (mut live_maximum_cost, mut live_maximum_quasi) =
            refresh_targets(&mut live_targets, &cross_dominated, &cached);
        if live_targets.is_empty() {
            continue;
        }
        let bucket = bucket_index[target_id];
        let id_offset = buckets[bucket].id_offset;
        let id_total = buckets[bucket].id_total;
        for k in 0..id_total {
            let candidate_id = bucket_ids[id_offset + k] as usize;
            if candidate_id == target_id || survivor_len[candidate_id] == 0 {
                continue;
            }
            let extra = (component_counts[candidate_id] as i32
                - component_counts[target_id] as i32)
                .max(1);
            if minimum_cost[candidate_id] + extra > live_maximum_cost
                || minimum_quasi[candidate_id] + extra > live_maximum_quasi
            {
                continue;
            }
            let candidate_start = survivor_start[candidate_id];
            let minimum_primary =
                cached[survivor_storage[candidate_start] as usize].key >> 32;
            let maximum_primary =
                cached[*live_targets.last().unwrap() as usize].key >> 32;
            if minimum_primary + extra as u64 > maximum_primary {
                continue;
            }
            let mut extra_seeds = extra;
            if !connectivity_exact_quotient(
                connectivity_pool.get(target_id as u32),
                connectivity_pool.get(candidate_id as u32),
                signature_words,
            ) {
                let difference = maximum_primary - minimum_primary;
                let capped = if difference > i32::MAX as u64 {
                    i32::MAX
                } else {
                    difference as i32
                };
                let maximum_penalty = (live_maximum_cost - minimum_cost[candidate_id])
                    .min(live_maximum_quasi - minimum_quasi[candidate_id])
                    .min(capped);
                extra_seeds = connectivity_merge_penalty(
                    connectivity_pool.get(candidate_id as u32),
                    connectivity_pool.get(target_id as u32),
                    signature_words,
                    maximum_penalty,
                );
                if extra_seeds <= 0
                    || extra_seeds == i32::MAX
                    || minimum_cost[candidate_id] + extra_seeds > live_maximum_cost
                    || minimum_quasi[candidate_id] + extra_seeds > live_maximum_quasi
                {
                    continue;
                }
                if minimum_primary + extra_seeds as u64 > maximum_primary {
                    continue;
                }
            }

            let candidate_len = survivor_len[candidate_id];
            let mut eligible_end = 0usize;
            let mut removed_target = false;
            for t in 0..live_targets.len() {
                let target = live_targets[t] as usize;
                let target_primary = cached[target].key >> 32;
                while eligible_end < candidate_len {
                    let candidate =
                        cached[survivor_storage[candidate_start + eligible_end] as usize].key
                            >> 32;
                    if candidate + extra_seeds as u64 <= target_primary {
                        eligible_end += 1;
                    } else {
                        break;
                    }
                }
                for j in 0..eligible_end {
                    let candidate = survivor_storage[candidate_start + j] as usize;
                    if cached[candidate].cost + extra_seeds > cached[target].cost {
                        continue;
                    }
                    if cached[candidate].quasi + extra_seeds > cached[target].quasi {
                        continue;
                    }
                    let allowance =
                        cached[target].cost - cached[candidate].cost - extra_seeds;
                    let lower_bound = (cached[target].flag_hits - cached[candidate].flag_hits)
                        .max(0)
                        + (cached[candidate].base_hits - cached[target].base_hits).max(0);
                    if lower_bound > allowance {
                        continue;
                    }
                    let candidate_hits = &table.entries[cached[candidate].entry as usize].0.hits;
                    let target_hits = &table.entries[cached[target].entry as usize].0.hits;
                    if F::penalty_at_most(candidate_hits, target_hits, base_mask, allowance) {
                        cross_dominated[target] = true;
                        removed_target = true;
                        break;
                    }
                }
            }
            if removed_target {
                let (maximum_cost, maximum_quasi) =
                    refresh_targets(&mut live_targets, &cross_dominated, &cached);
                live_maximum_cost = maximum_cost;
                live_maximum_quasi = maximum_quasi;
                if live_targets.is_empty() {
                    break;
                }
            }
        }
    }

    let mut removed = 0usize;
    for index in 0..cached.len() {
        if exact_dominated[index] || cross_dominated[index] {
            table.erase(cached[index].entry as usize);
            removed += 1;
        }
    }
    removed
}
