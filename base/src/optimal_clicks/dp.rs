//! 零区归一化的因子计划与前沿动态规划核心。

use super::bits::{Bits, FactorBits, FactorState};
use super::connectivity::{
    connectivity_coarsens, connectivity_exact_quotient, same_union,
};
use super::dominance::prune_dominated;
use super::model::{ordered_model, reduce_candidates, Model};
use super::order::choose_order;
use super::table::{ConnectivityPool, FactorTable};

pub(super) struct FactorPlan {
    scopes: Vec<Vec<usize>>,
    is_flag: Vec<bool>,
    first: Vec<usize>,
    last: Vec<usize>,
    slot: Vec<usize>,
    slot_count: usize,
}

/// 空区从 base factor 中移除，改为在其首个候选格处无条件进入的连通分量。
fn make_factor_plan(model: &Model) -> FactorPlan {
    let mut scopes = Vec::new();
    let mut is_flag = Vec::new();
    let mut add_scopes = |source: &[Vec<usize>], flag: bool, skip_first: usize| {
        for (index, scope) in source.iter().enumerate() {
            if !flag && index < skip_first {
                continue;
            }
            if scope.is_empty() {
                continue;
            }
            scopes.push(scope.clone());
            is_flag.push(flag);
        }
    };
    add_scopes(&model.mine_scopes, true, 0);
    add_scopes(&model.base_scopes, false, model.zero_scopes.len());
    let factor_count = scopes.len();
    let mut first = vec![0usize; factor_count];
    let mut last = vec![0usize; factor_count];
    let mut slot = vec![0usize; factor_count];
    for f in 0..factor_count {
        first[f] = scopes[f][0];
        last[f] = scopes[f][scopes[f].len() - 1];
    }
    let mut order: Vec<usize> = (0..factor_count).collect();
    order.sort_unstable_by_key(|&f| (first[f], last[f], f));
    let mut slot_last: Vec<usize> = Vec::new();
    for &f in &order {
        let mut chosen = None;
        for (s, &owner) in slot_last.iter().enumerate() {
            if owner < first[f] {
                chosen = Some(s);
                break;
            }
        }
        let s = match chosen {
            Some(s) => {
                slot_last[s] = last[f];
                s
            }
            None => {
                slot_last.push(last[f]);
                slot_last.len() - 1
            }
        };
        slot[f] = s;
    }
    FactorPlan {
        slot_count: slot_last.len(),
        scopes,
        is_flag,
        first,
        last,
        slot,
    }
}

#[derive(Clone, Copy, Default)]
struct ConnectivityTransition {
    connectivity_id: u32,
    closed: i32,
    hash_seed: u64,
}

#[derive(Default)]
struct TransitionScratch {
    out: Vec<u64>,
    offsets: Vec<usize>,
    merged: Vec<u64>,
    projected: Vec<u64>,
    canonical: Vec<u64>,
}

fn connectivity_transition(
    old_signature: &[u64],
    selected: bool,
    signature_words: usize,
    current_slot: i32,
    future_words: &[u64],
    next_pool: &mut ConnectivityPool,
    scratch: &mut TransitionScratch,
) -> ConnectivityTransition {
    let mut closed = 0i32;
    let id: u32;
    if signature_words == 1 {
        let current_bit = if current_slot >= 0 {
            1u64 << current_slot
        } else {
            0
        };
        let mut merged = if selected { future_words[0] } else { 0 };
        scratch.out.clear();
        for &component in old_signature {
            let remaining = component & !current_bit;
            if selected && (component & current_bit) != 0 {
                merged |= remaining;
            } else if remaining != 0 {
                scratch.out.push(remaining);
            } else {
                closed += 1;
            }
        }
        if selected {
            if merged != 0 {
                scratch.out.push(merged);
            } else {
                closed += 1;
            }
        }
        scratch.out.sort_unstable();
        id = next_pool.intern(&scratch.out);
    } else {
        scratch.merged.clear();
        scratch.merged.resize(signature_words, 0);
        if selected {
            scratch.merged.copy_from_slice(&future_words[..signature_words]);
        }
        scratch.out.clear();
        scratch.offsets.clear();
        let mut offset = 0usize;
        while offset < old_signature.len() {
            let current = current_slot as usize;
            let touches = current_slot >= 0
                && (old_signature[offset + current / 64] >> (current % 64)) & 1 != 0;
            scratch.projected.clear();
            scratch
                .projected
                .extend_from_slice(&old_signature[offset..offset + signature_words]);
            if current_slot >= 0 {
                scratch.projected[current / 64] &= !(1u64 << (current % 64));
            }
            if selected && touches {
                for word in 0..signature_words {
                    scratch.merged[word] |= scratch.projected[word];
                }
            } else {
                let start = scratch.out.len();
                let mut nonempty = false;
                for &value in &scratch.projected {
                    scratch.out.push(value);
                    nonempty |= value != 0;
                }
                if nonempty {
                    scratch.offsets.push(start);
                } else {
                    scratch.out.truncate(start);
                    closed += 1;
                }
            }
            offset += signature_words;
        }
        if selected {
            let nonempty = scratch.merged.iter().any(|&value| value != 0);
            if nonempty {
                scratch.offsets.push(scratch.out.len());
                scratch.out.extend_from_slice(&scratch.merged);
            } else {
                closed += 1;
            }
        }
        {
            let out = &scratch.out;
            scratch.offsets.sort_unstable_by(|&a, &b| {
                for word in 0..signature_words {
                    let left = out[a + word];
                    let right = out[b + word];
                    if left != right {
                        return left.cmp(&right);
                    }
                }
                std::cmp::Ordering::Equal
            });
        }
        scratch.canonical.clear();
        scratch
            .canonical
            .reserve(scratch.offsets.len() * signature_words);
        for &offset in &scratch.offsets {
            scratch
                .canonical
                .extend_from_slice(&scratch.out[offset..offset + signature_words]);
        }
        id = next_pool.intern(&scratch.canonical);
    }
    ConnectivityTransition {
        connectivity_id: id,
        closed,
        hash_seed: super::bits::hash_combine(0, id as u64),
    }
}

fn is_small_standard_board(height: usize, width: usize, mine_count: usize) -> bool {
    (height == 9 && width == 9 && mine_count == 10)
        || (height == 16 && width == 16 && mine_count == 40)
}

fn solve_frontier_core<F: FactorBits>(model: &Model, factors: &FactorPlan) -> usize {
    let q = model.candidates.len();
    let factor_words = (factors.slot_count + 63) / 64;
    let chosen_words = (q + 63) / 64;
    let zero_factors = F::zero(factor_words);

    let mut factor_member = vec![zero_factors.clone(); q];
    let mut flag_member = vec![zero_factors.clone(); q];
    let mut base_member = vec![zero_factors.clone(); q];
    let mut active_after = vec![zero_factors.clone(); q];
    let mut base_after = vec![zero_factors.clone(); q];
    for f in 0..factors.scopes.len() {
        let slot = factors.slot[f];
        for &variable in &factors.scopes[f] {
            factor_member[variable].set(slot);
            if factors.is_flag[f] {
                flag_member[variable].set(slot);
            } else {
                base_member[variable].set(slot);
            }
        }
        for i in factors.first[f]..factors.last[f] {
            active_after[i].set(slot);
            if !factors.is_flag[f] {
                base_after[i].set(slot);
            }
        }
    }

    let zero_count = model.zero_scopes.len();
    let mut zero_memberships: Vec<Vec<usize>> = vec![Vec::new(); q];
    for z in 0..zero_count {
        for &variable in &model.zero_scopes[z] {
            zero_memberships[variable].push(z);
        }
    }

    let mut future_neighbors = vec![Bits::new(chosen_words); q];
    for i in 0..q {
        for &other in &model.graph[i] {
            if other > i {
                future_neighbors[i].set(other);
            }
        }
        for &z in &zero_memberships[i] {
            for &other in &model.zero_scopes[z] {
                if other > i {
                    future_neighbors[i].set(other);
                }
            }
        }
    }

    let mut first_contact = vec![q; q];
    for i in 0..q {
        for candidate in (i + 1)..q {
            if future_neighbors[i].test(candidate) {
                first_contact[candidate] = first_contact[candidate].min(i);
            }
        }
    }
    // 必开空区在其首个相邻决策之前进入，因此其首个候选也需要一个连通性槽位。
    for scope in &model.zero_scopes {
        if scope.is_empty() {
            continue;
        }
        let first = scope[0];
        for &candidate in scope {
            first_contact[candidate] = first_contact[candidate].min(first);
        }
    }
    let mut contact_order: Vec<usize> = (0..q).filter(|&c| first_contact[c] < q).collect();
    contact_order.sort_unstable_by_key(|&c| (first_contact[c], c));

    let mut connectivity_slot = vec![-1i32; q];
    let mut slot_last: Vec<usize> = Vec::new();
    for &candidate in &contact_order {
        let mut chosen = None;
        for (s, &owner) in slot_last.iter().enumerate() {
            if owner < first_contact[candidate] {
                chosen = Some(s);
                break;
            }
        }
        let s = match chosen {
            Some(s) => {
                slot_last[s] = candidate;
                s
            }
            None => {
                slot_last.push(candidate);
                slot_last.len() - 1
            }
        };
        connectivity_slot[candidate] = s as i32;
    }
    let compact_connectivity = slot_last.len() <= 128;
    let compact_signature_words = 1usize.max((slot_last.len() + 63) / 64);
    let mut compact_future_neighbors: Vec<u64> = Vec::new();
    if compact_connectivity {
        compact_future_neighbors = vec![0u64; q * compact_signature_words];
        for i in 0..q {
            for candidate in (i + 1)..q {
                if !future_neighbors[i].test(candidate) {
                    continue;
                }
                let slot = connectivity_slot[candidate];
                if slot >= 0 {
                    compact_future_neighbors[i * compact_signature_words + slot as usize / 64] |=
                        1u64 << (slot as usize % 64);
                }
            }
        }
    }

    let mut pending_flags = vec![zero_factors.clone(); q];
    let mut pending_bases = vec![zero_factors.clone(); q];
    for i in 0..q {
        pending_flags[i] = flag_member[i].clone();
        pending_flags[i].retain(&active_after[i]);
        pending_bases[i] = base_member[i].clone();
        pending_bases[i].retain(&active_after[i]);
    }

    let words = if compact_connectivity {
        compact_signature_words
    } else {
        chosen_words
    };
    let mut entering_zeros: Vec<Vec<u64>> = vec![Vec::new(); q];
    let mut entering_zero_count = vec![0i32; q];
    for scope in &model.zero_scopes {
        if scope.is_empty() {
            continue;
        }
        let first = scope[0];
        let entering = &mut entering_zeros[first];
        let offset = entering.len();
        entering.resize(offset + words, 0);
        for &candidate in scope {
            let position = if compact_connectivity {
                connectivity_slot[candidate] as usize
            } else {
                candidate
            };
            entering[offset + position / 64] |= 1u64 << (position % 64);
        }
        entering_zero_count[first] += 1;
    }

    let signature_words = if compact_connectivity {
        compact_signature_words
    } else {
        chosen_words
    };
    let mut table: FactorTable<F> = FactorTable::new();
    table.reserve(16);
    {
        let initial_hits = F::zero(factor_words);
        let hash = initial_hits.hash_append(0);
        let state = FactorState {
            connectivity_id: 0,
            hits: initial_hits,
        };
        table.find_or_emplace(state, hash, model.three_bv() as i32);
    }
    let mut pool = ConnectivityPool::new();
    let mut next_pool = ConnectivityPool::new();
    let mut next: FactorTable<F> = FactorTable::new();
    let mut scratch = TransitionScratch::default();
    let mut with_zeros: Vec<u64> = Vec::new();

    for i in 0..q {
        next.reserve(table.live_len() * 2 + 16);
        next_pool.reset(pool.len() * 2 + 16);
        let connectivity_count = pool.len();
        let mut cache = vec![[ConnectivityTransition::default(); 2]; connectivity_count];
        let mut ready = vec![false; connectivity_count];
        let mut penalties = vec![[i32::MAX; 2]; connectivity_count];
        let current_slot = if compact_connectivity {
            connectivity_slot[i]
        } else {
            i as i32
        };
        let future_slice: &[u64] = if compact_connectivity {
            &compact_future_neighbors
                [i * compact_signature_words..(i + 1) * compact_signature_words]
        } else {
            future_neighbors[i].data()
        };

        for entry_index in 0..table.entries.len() {
            if !table.alive[entry_index] {
                continue;
            }
            let old_connectivity = table.entries[entry_index].0.connectivity_id;
            let old_cost = table.entries[entry_index].1;
            if !ready[old_connectivity as usize] {
                let previous = pool.get(old_connectivity);
                let entering = &entering_zeros[i];
                let old_signature: &[u64] = if !entering.is_empty() {
                    with_zeros.clear();
                    with_zeros.extend_from_slice(previous);
                    with_zeros.extend_from_slice(entering);
                    &with_zeros
                } else {
                    previous
                };
                let mut computed = [ConnectivityTransition::default(); 2];
                for selected in 0..2 {
                    computed[selected] = connectivity_transition(
                        old_signature,
                        selected == 1,
                        signature_words,
                        current_slot,
                        future_slice,
                        &mut next_pool,
                        &mut scratch,
                    );
                }
                if computed[0].connectivity_id == computed[1].connectivity_id {
                    penalties[old_connectivity as usize] = [0, 0];
                } else {
                    let skip = next_pool.get(computed[0].connectivity_id);
                    let take = next_pool.get(computed[1].connectivity_id);
                    if same_union(skip, take, signature_words) {
                        if connectivity_coarsens(skip, take, signature_words) {
                            penalties[old_connectivity as usize][0] = 0;
                        } else if connectivity_exact_quotient(take, skip, signature_words) {
                            penalties[old_connectivity as usize][0] =
                                ((skip.len() - take.len()) / signature_words) as i32;
                        }
                        if connectivity_coarsens(take, skip, signature_words) {
                            penalties[old_connectivity as usize][1] = 0;
                        } else if connectivity_exact_quotient(skip, take, signature_words) {
                            penalties[old_connectivity as usize][1] =
                                ((take.len() - skip.len()) / signature_words) as i32;
                        }
                    }
                }
                cache[old_connectivity as usize] = computed;
                ready[old_connectivity as usize] = true;
            }

            let old_hits = &table.entries[entry_index].0.hits;
            let new_flags = F::count_new_and(&factor_member[i], old_hits, &flag_member[i]);
            let new_bases = F::count_new_and(&factor_member[i], old_hits, &base_member[i]);
            let branch = &cache[old_connectivity as usize];
            let penalty = &penalties[old_connectivity as usize];
            let delta = 1 + branch[1].closed - branch[0].closed + new_flags - new_bases;
            let mut first_selected = 0i32;
            let mut last_selected = 1i32;
            if penalty[0] != i32::MAX
                && delta >= penalty[0]
                && delta
                    >= penalty[0]
                        + F::count_new_and(&factor_member[i], old_hits, &pending_flags[i])
            {
                last_selected = 0;
            } else if penalty[1] != i32::MAX
                && -delta >= penalty[1]
                && -delta
                    >= penalty[1]
                        + F::count_new_and(&factor_member[i], old_hits, &pending_bases[i])
            {
                first_selected = 1;
            }
            for selected in first_selected..=last_selected {
                let mut new_hits = old_hits.clone();
                let factor_cost = if selected == 1 {
                    new_flags - new_bases
                } else {
                    0
                };
                if selected == 1 {
                    new_hits.add(&factor_member[i]);
                }
                new_hits.retain(&active_after[i]);
                let connection = branch[selected as usize];
                let new_cost = old_cost + selected + connection.closed + factor_cost
                    - entering_zero_count[i];
                let hash = new_hits.hash_append(connection.hash_seed);
                let state = FactorState {
                    connectivity_id: connection.connectivity_id,
                    hits: new_hits,
                };
                let (index, inserted) = next.find_or_emplace(state, hash, new_cost);
                if !inserted && new_cost < next.entries[index].1 {
                    next.entries[index].1 = new_cost;
                }
            }
        }

        // 释放上一层的记录与连通性池，但保留稠密表容量。
        table.clear_for_reuse();
        {
            let mut released = ConnectivityPool::new();
            pool.swap(&mut released);
        }
        let prune_now = i % 2 == 1 || i + 1 == q;
        if prune_now {
            next.release_lookup_index();
            prune_dominated(&mut next, &base_after[i], &next_pool, signature_words);
        }
        table.swap(&mut next);
        pool.swap(&mut next_pool);
    }

    let final_state = FactorState {
        connectivity_id: 0,
        hits: F::zero(factor_words),
    };
    match table.find(&final_state) {
        Some(index) => table.entries[index].1.max(0) as usize,
        None => model.three_bv(),
    }
}

pub(super) fn solve(model: &Model) -> usize {
    let reduction = reduce_candidates(model);
    let model = reduction.model;
    let plain_only = is_small_standard_board(model.height, model.width, model.mine_count());
    let (order, _name) = choose_order(&model, plain_only);
    let model = ordered_model(&model, &order);
    let factors = make_factor_plan(&model);
    if factors.slot_count <= 64 {
        solve_frontier_core::<u64>(&model, &factors)
    } else {
        solve_frontier_core::<Bits>(&model, &factors)
    }
}
