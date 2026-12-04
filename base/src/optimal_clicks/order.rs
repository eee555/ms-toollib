//! 候选处理顺序规划。
//!
//! 对应 doms C++ 的宽度估计、smart line order、dynamic band DP 与窗口精化。

use super::model::Model;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct WidthEstimate {
    pub(super) max_total: usize,
    pub(super) max_graph: usize,
    pub(super) max_factors: usize,
    pub(super) work: u64,
}

fn saturated_add(a: u64, b: u64) -> u64 {
    a.saturating_add(b)
}

fn estimated_cut_work(width: usize) -> u64 {
    1u64 << width.min(60)
}

pub(super) fn order_indices(model: &Model, by_columns: bool, band: usize, reverse: bool) -> Vec<usize> {
    let band = band.max(1);
    let mut order: Vec<usize> = (0..model.candidates.len()).collect();
    let rows = model.height;
    let columns = model.width;
    order.sort_unstable_by_key(|&i| {
        let cell = model.candidates[i];
        let r = cell / columns;
        let c = cell % columns;
        if by_columns {
            let line = if reverse { columns - 1 - c } else { c };
            (line / band, r, line % band)
        } else {
            let line = if reverse { rows - 1 - r } else { r };
            (line / band, c, line % band)
        }
    });
    order
}

#[derive(Clone, Copy)]
pub(super) enum ScopeRef {
    Mine(usize),
    Base(usize),
}

pub(super) struct WidthEstimateSelection {
    pub(super) vertices: Vec<usize>,
    pub(super) openings: Vec<usize>,
    pub(super) factors: Vec<ScopeRef>,
}

fn scope_of<'a>(model: &'a Model, reference: ScopeRef) -> &'a [usize] {
    match reference {
        ScopeRef::Mine(m) => &model.mine_scopes[m],
        ScopeRef::Base(b) => &model.base_scopes[b],
    }
}

pub(super) fn width_estimate_from_inverse(
    model: &Model,
    inverse: &[usize],
    first_cut: usize,
    end_cut: usize,
    graph_delta: &mut [i32],
    factor_delta: &mut [i32],
    selection: Option<&WidthEstimateSelection>,
) -> WidthEstimate {
    let q = inverse.len();
    graph_delta.iter_mut().for_each(|v| *v = 0);
    factor_delta.iter_mut().for_each(|v| *v = 0);

    let mut add_vertex = |old: usize| {
        let position = inverse[old];
        let mut last = position;
        for &other in &model.graph[old] {
            last = last.max(inverse[other]);
        }
        if last > position {
            graph_delta[position] += 1;
            graph_delta[last] -= 1;
        }
    };
    let add_scope = |scope: &[usize], delta: &mut [i32]| {
        if scope.is_empty() {
            return;
        }
        let mut first = q;
        let mut last = 0usize;
        for &item in scope {
            first = first.min(inverse[item]);
            last = last.max(inverse[item]);
        }
        if first < last {
            delta[first] += 1;
            delta[last] -= 1;
        }
    };

    if let Some(selection) = selection {
        for &old in &selection.vertices {
            add_vertex(old);
        }
        for &z in &selection.openings {
            add_scope(&model.zero_scopes[z], graph_delta);
        }
        for &reference in &selection.factors {
            add_scope(scope_of(model, reference), factor_delta);
        }
    } else {
        for old in 0..q {
            add_vertex(old);
        }
        for scope in &model.zero_scopes {
            add_scope(scope, graph_delta);
        }
        for scope in &model.mine_scopes {
            add_scope(scope, factor_delta);
        }
        for scope in &model.base_scopes {
            add_scope(scope, factor_delta);
        }
    }

    let mut max_graph = 0usize;
    let mut max_factors = 0usize;
    let mut max_total = 0usize;
    let mut work = 0u64;
    let mut graph = 0i32;
    let mut factors = 0i32;
    for cut in 0..end_cut {
        graph += graph_delta[cut];
        factors += factor_delta[cut];
        if cut < first_cut {
            continue;
        }
        let graph_usize = graph.max(0) as usize;
        let factors_usize = factors.max(0) as usize;
        max_graph = max_graph.max(graph_usize);
        max_factors = max_factors.max(factors_usize);
        max_total = max_total.max(graph_usize + factors_usize);
        work = saturated_add(work, estimated_cut_work(graph_usize + factors_usize));
    }
    WidthEstimate {
        max_total,
        max_graph,
        max_factors,
        work,
    }
}

pub(super) fn width_estimate(model: &Model, order: &[usize]) -> WidthEstimate {
    let q = order.len();
    let mut inverse = vec![0usize; q];
    for (position, &old) in order.iter().enumerate() {
        inverse[old] = position;
    }
    let mut graph_delta = vec![0i32; q + 1];
    let mut factor_delta = vec![0i32; q + 1];
    let end_cut = q.saturating_sub(1);
    width_estimate_from_inverse(
        model,
        &inverse,
        0,
        end_cut,
        &mut graph_delta,
        &mut factor_delta,
        None,
    )
}

/// 子集 zeta 变换：`counts[mask] = sum_{sub subset of mask} counts[sub]`。
fn subset_zeta(counts: &mut [i32]) {
    let size = counts.len();
    let mut half = 1usize;
    while half < size {
        let mut block = 0usize;
        while block < size {
            for offset in 0..half {
                counts[block + half + offset] += counts[block + offset];
            }
            block += 2 * half;
        }
        half *= 2;
    }
}

/// 统计单个作用域在某一扫描线上的切面贡献。
#[allow(clippy::too_many_arguments)]
fn count_scope(
    scope: &[usize],
    line_number: usize,
    sweep_lines: &[usize],
    local_bit: &[i32],
    before_only: &mut [i32],
    after_only: &mut [i32],
    always: &mut i32,
    before_total: &mut i32,
    after_total: &mut i32,
    current_total: &mut i32,
) {
    let mut before = false;
    let mut after = false;
    let mut mask = 0usize;
    for &candidate in scope {
        let candidate_line = sweep_lines[candidate];
        if candidate_line < line_number {
            before = true;
        } else if candidate_line > line_number {
            after = true;
        } else {
            mask |= 1usize << local_bit[candidate];
        }
    }
    if before && after {
        *always += 1;
    } else if before {
        before_only[mask] += 1;
        *before_total += 1;
    } else if after {
        after_only[mask] += 1;
        *after_total += 1;
    } else if mask != 0 {
        before_only[mask] += 1;
        after_only[mask] += 1;
        *current_total += 1;
    }
}

/// 计算候选子集在一条扫描线上的切面代价。
#[allow(clippy::too_many_arguments)]
fn crossing_counts(
    first: &[Vec<usize>],
    first_extents: &[(usize, usize)],
    second: Option<(&[Vec<usize>], &[(usize, usize)])>,
    line_number: usize,
    sweep_lines: &[usize],
    local_bit: &[i32],
    state_count: usize,
    all: usize,
) -> Vec<i32> {
    let mut before_only = vec![0i32; state_count];
    let mut after_only = vec![0i32; state_count];
    let mut always = 0i32;
    let mut before_total = 0i32;
    let mut after_total = 0i32;
    let mut current_total = 0i32;
    let mut visit = |scopes: &[Vec<usize>], extents: &[(usize, usize)]| {
        for (scope, &(begin, end)) in scopes.iter().zip(extents) {
            if begin > line_number || end < line_number {
                continue;
            }
            if begin < line_number && end > line_number {
                always += 1;
            } else {
                count_scope(
                    scope,
                    line_number,
                    sweep_lines,
                    local_bit,
                    &mut before_only,
                    &mut after_only,
                    &mut always,
                    &mut before_total,
                    &mut after_total,
                    &mut current_total,
                );
            }
        }
    };
    if let Some((scopes, extents)) = second {
        visit(first, first_extents);
        visit(scopes, extents);
    } else {
        visit(first, first_extents);
    }
    subset_zeta(&mut before_only);
    subset_zeta(&mut after_only);
    let mut answer = vec![always; state_count];
    for mask in 0..state_count {
        answer[mask] += before_total - before_only[mask];
        answer[mask] += after_total - after_only[all ^ mask];
        answer[mask] += current_total;
    }
    answer
}

/// 在每条扫描线内部做精确子集 DP，同时保留全局条带扫描。
pub(super) fn smart_line_order_indices(model: &Model, by_columns: bool, reverse: bool) -> Vec<usize> {
    let q = model.candidates.len();
    let line_count = if by_columns { model.width } else { model.height };
    let primary = |candidate: usize| {
        let cell = model.candidates[candidate];
        if by_columns {
            cell % model.width
        } else {
            cell / model.width
        }
    };
    let secondary = |candidate: usize| {
        let cell = model.candidates[candidate];
        if by_columns {
            cell / model.width
        } else {
            cell % model.width
        }
    };
    let sweep_lines: Vec<usize> = (0..q)
        .map(|candidate| {
            let line = primary(candidate);
            if reverse {
                line_count - 1 - line
            } else {
                line
            }
        })
        .collect();

    // 只保留与当前线相交的作用域需要详细扫描。
    let scope_extents = |scopes: &[Vec<usize>]| -> Vec<(usize, usize)> {
        scopes
            .iter()
            .map(|scope| {
                let mut first = line_count;
                let mut last = 0usize;
                for &candidate in scope {
                    let line = sweep_lines[candidate];
                    first = first.min(line);
                    last = last.max(line);
                }
                (first, last)
            })
            .collect()
    };
    let zero_extents = scope_extents(&model.zero_scopes);
    let mine_extents = scope_extents(&model.mine_scopes);
    let base_extents = scope_extents(&model.base_scopes);

    let mut lines: Vec<Vec<usize>> = vec![Vec::new(); line_count];
    for candidate in 0..q {
        lines[primary(candidate)].push(candidate);
    }
    for line in &mut lines {
        line.sort_unstable_by_key(|&candidate| secondary(candidate));
    }

    let mut result = Vec::with_capacity(q);
    for line_number in 0..line_count {
        let physical_line = if reverse {
            line_count - 1 - line_number
        } else {
            line_number
        };
        let line = &lines[physical_line];
        let p = line.len();
        if p <= 1 || p > 20 {
            result.extend_from_slice(line);
            continue;
        }

        let state_count = 1usize << p;
        let all = state_count - 1;
        let mut local_bit = vec![-1i32; q];
        for (bit, &candidate) in line.iter().enumerate() {
            local_bit[candidate] = bit as i32;
        }

        let mut graph_cost = crossing_counts(
            &model.zero_scopes,
            &zero_extents,
            None,
            line_number,
            &sweep_lines,
            &local_bit,
            state_count,
            all,
        );
        let factor_cost = crossing_counts(
            &model.mine_scopes,
            &mine_extents,
            Some((&model.base_scopes, &base_extents)),
            line_number,
            &sweep_lines,
            &local_bit,
            state_count,
            all,
        );

        // 已处理但仍有未处理邻居的连通性顶点。
        let mut old_masks = vec![0i32; state_count];
        let mut old_total = 0i32;
        let mut old_always = 0i32;
        for candidate in 0..q {
            if sweep_lines[candidate] >= line_number {
                continue;
            }
            let mut later = false;
            let mut mask = 0usize;
            for &neighbor in &model.graph[candidate] {
                let neighbor_line = sweep_lines[neighbor];
                if neighbor_line > line_number {
                    later = true;
                } else if neighbor_line == line_number {
                    mask |= 1usize << local_bit[neighbor];
                }
            }
            if later {
                old_always += 1;
            } else if mask != 0 {
                old_masks[mask] += 1;
                old_total += 1;
            }
        }
        for bit in 0..p {
            let mut closed_mask = 1usize << bit;
            let mut has_later_neighbor = false;
            for &neighbor in &model.graph[line[bit]] {
                let neighbor_line = sweep_lines[neighbor];
                if neighbor_line > line_number {
                    has_later_neighbor = true;
                } else if neighbor_line == line_number {
                    closed_mask |= 1usize << local_bit[neighbor];
                }
            }
            if !has_later_neighbor {
                old_masks[closed_mask] += 1;
            }
        }
        subset_zeta(&mut old_masks);
        for mask in 0..state_count {
            graph_cost[mask] += old_always + old_total + mask.count_ones() as i32 - old_masks[mask];
        }

        #[derive(Clone, Copy)]
        struct PathScore {
            max_total: usize,
            max_graph: usize,
            max_factors: usize,
            work: u64,
        }
        let less_score = |a: &PathScore, b: &PathScore| {
            (a.max_total, a.max_graph, a.max_factors, a.work)
                < (b.max_total, b.max_graph, b.max_factors, b.work)
        };

        let mut best = vec![
            PathScore {
                max_total: usize::MAX,
                max_graph: usize::MAX,
                max_factors: usize::MAX,
                work: u64::MAX,
            };
            state_count
        ];
        let mut predecessor = vec![-1i32; state_count];
        let total0 = (graph_cost[0] + factor_cost[0]).max(0) as usize;
        best[0] = PathScore {
            max_total: total0,
            max_graph: graph_cost[0].max(0) as usize,
            max_factors: factor_cost[0].max(0) as usize,
            work: estimated_cut_work(total0),
        };
        for mask in 1..state_count {
            let graph = graph_cost[mask].max(0) as usize;
            let factors = factor_cost[mask].max(0) as usize;
            let total = graph + factors;
            let cut_work = estimated_cut_work(total);
            let mut best_score = PathScore {
                max_total: usize::MAX,
                max_graph: usize::MAX,
                max_factors: usize::MAX,
                work: u64::MAX,
            };
            let mut best_bit = -1i32;
            let mut choices = mask;
            while choices != 0 {
                let bit = choices.trailing_zeros() as usize;
                choices &= choices - 1;
                let previous = mask ^ (1usize << bit);
                let mut score = best[previous];
                score.max_total = score.max_total.max(total);
                score.max_graph = score.max_graph.max(graph);
                score.max_factors = score.max_factors.max(factors);
                score.work = saturated_add(score.work, cut_work);
                if best_bit < 0 || less_score(&score, &best_score) {
                    best_score = score;
                    best_bit = bit as i32;
                }
            }
            best[mask] = best_score;
            predecessor[mask] = best_bit;
        }
        let mut reversed = Vec::with_capacity(p);
        let mut mask = all;
        while mask != 0 {
            let bit = predecessor[mask] as usize;
            reversed.push(line[bit]);
            mask ^= 1usize << bit;
        }
        reversed.reverse();
        result.extend(reversed);
    }
    result
}

fn candidate_band_sizes(size: usize) -> Vec<usize> {
    let mut values = vec![1usize];
    if size > 1 {
        values.push(size);
    }
    let mut value = 2usize;
    while value < size {
        values.push(value);
        value *= 2;
    }
    values.sort_unstable();
    values.dedup();
    values
}

pub(super) struct DynamicBandOrder {
    pub(super) order: Vec<usize>,
    pub(super) widths: Vec<usize>,
}

struct Edge {
    estimate: WidthEstimate,
    inside: Vec<usize>,
}

fn merge_by_secondary(a: &[usize], b: &[usize], model: &Model, by_columns: bool) -> Vec<usize> {
    let secondary = |candidate: usize| {
        let cell = model.candidates[candidate];
        if by_columns {
            cell / model.width
        } else {
            cell % model.width
        }
    };
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        if secondary(a[i]) <= secondary(b[j]) {
            out.push(a[i]);
            i += 1;
        } else {
            out.push(b[j]);
            j += 1;
        }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}

/// 在每个宽度不超过 8 的条带内选择切面宽度最优的划分。
pub(super) fn dynamic_band_order(model: &Model, by_columns: bool, reverse: bool) -> DynamicBandOrder {
    let lines = if by_columns { model.width } else { model.height };
    let max_band = lines.min(8);
    let q = model.candidates.len();
    let mut by_line: Vec<Vec<usize>> = vec![Vec::new(); lines];
    for i in 0..q {
        let cell = model.candidates[i];
        let physical = if by_columns { cell % model.width } else { cell / model.width };
        let line = if reverse { lines - 1 - physical } else { physical };
        by_line[line].push(i);
    }
    let secondary = |i: usize| {
        let cell = model.candidates[i];
        if by_columns {
            cell / model.width
        } else {
            cell % model.width
        }
    };
    let mut prefix = vec![0usize; lines + 1];
    for line in 0..lines {
        by_line[line].sort_unstable_by_key(|&i| secondary(i));
        prefix[line + 1] = prefix[line] + by_line[line].len();
    }

    let mut plain_inverse = vec![0usize; q];
    for line in 0..lines {
        let mut position = prefix[line];
        for &candidate in &by_line[line] {
            plain_inverse[candidate] = position;
            position += 1;
        }
    }
    let mut graph_delta = vec![0i32; q + 1];
    let mut factor_delta = vec![0i32; q + 1];
    let sweep_line = |candidate: usize| {
        let cell = model.candidates[candidate];
        let physical = if by_columns { cell % model.width } else { cell / model.width };
        if reverse {
            lines - 1 - physical
        } else {
            physical
        }
    };
    let mut vertex_extents = vec![(0usize, 0usize); q];
    for candidate in 0..q {
        let first = sweep_line(candidate);
        let mut last = first;
        for &other in &model.graph[candidate] {
            last = last.max(sweep_line(other));
        }
        vertex_extents[candidate] = (first, last);
    }
    let zero_extents: Vec<(usize, usize)> = model
        .zero_scopes
        .iter()
        .map(|scope| {
            let mut first = lines;
            let mut last = 0usize;
            for &item in scope {
                let line = sweep_line(item);
                first = first.min(line);
                last = last.max(line);
            }
            (first, last)
        })
        .collect();
    let mine_extents: Vec<(usize, usize)> = model
        .mine_scopes
        .iter()
        .map(|scope| {
            let mut first = lines;
            let mut last = 0usize;
            for &item in scope {
                let line = sweep_line(item);
                first = first.min(line);
                last = last.max(line);
            }
            (first, last)
        })
        .collect();
    let base_extents: Vec<(usize, usize)> = model
        .base_scopes
        .iter()
        .map(|scope| {
            let mut first = lines;
            let mut last = 0usize;
            for &item in scope {
                let line = sweep_line(item);
                first = first.min(line);
                last = last.max(line);
            }
            (first, last)
        })
        .collect();

    let mut selection = WidthEstimateSelection {
        vertices: Vec::new(),
        openings: Vec::new(),
        factors: Vec::new(),
    };
    let mut edges: Vec<Vec<Edge>> = (0..lines).map(|_| Vec::new()).collect();
    let mut inverse = vec![0usize; q];
    for start in 0..lines {
        let limit = lines.min(start + max_band);
        selection.vertices.clear();
        selection.openings.clear();
        selection.factors.clear();
        for (candidate, &(first, last)) in vertex_extents.iter().enumerate() {
            if first < limit && last >= start {
                selection.vertices.push(candidate);
            }
        }
        for (index, &(first, last)) in zero_extents.iter().enumerate() {
            if first < limit && last >= start && !model.zero_scopes[index].is_empty() {
                selection.openings.push(index);
            }
        }
        for (index, &(first, last)) in mine_extents.iter().enumerate() {
            if first < limit && last >= start && !model.mine_scopes[index].is_empty() {
                selection.factors.push(ScopeRef::Mine(index));
            }
        }
        for (index, &(first, last)) in base_extents.iter().enumerate() {
            if first < limit && last >= start && !model.base_scopes[index].is_empty() {
                selection.factors.push(ScopeRef::Base(index));
            }
        }
        inverse.copy_from_slice(&plain_inverse);
        let band_limit = lines.min(start + max_band);
        for end in (start + 1)..=band_limit {
            let added = &by_line[end - 1];
            let inside = if end == start + 1 {
                added.clone()
            } else {
                let previous = &edges[start][end - start - 2].inside;
                merge_by_secondary(previous, added, model, by_columns)
            };
            let mut position = prefix[start];
            for &candidate in &inside {
                inverse[candidate] = position;
                position += 1;
            }
            let estimate = width_estimate_from_inverse(
                model,
                &inverse,
                prefix[start],
                prefix[end].min(q.saturating_sub(1)),
                &mut graph_delta,
                &mut factor_delta,
                Some(&selection),
            );
            edges[start].push(Edge { estimate, inside });
        }
    }

    let infinity = usize::MAX;
    let mut min_total = vec![infinity; lines + 1];
    min_total[0] = 0;
    for end in 1..=lines {
        let low = end.saturating_sub(max_band);
        let mut value = infinity;
        for start in low..end {
            let estimate = edges[start][end - start - 1].estimate;
            value = value.min(min_total[start].max(estimate.max_total));
        }
        min_total[end] = value;
    }

    let mut min_graph = vec![infinity; lines + 1];
    min_graph[0] = 0;
    for end in 1..=lines {
        let low = end.saturating_sub(max_band);
        let mut value = infinity;
        for start in low..end {
            let estimate = edges[start][end - start - 1].estimate;
            if estimate.max_total > min_total[lines] || min_graph[start] == infinity {
                continue;
            }
            value = value.min(min_graph[start].max(estimate.max_graph));
        }
        min_graph[end] = value;
    }

    let mut min_work = vec![u64::MAX; lines + 1];
    let mut previous = vec![-1i32; lines + 1];
    min_work[0] = 0;
    for end in 1..=lines {
        let low = end.saturating_sub(max_band);
        for start in low..end {
            let estimate = edges[start][end - start - 1].estimate;
            if estimate.max_total > min_total[lines]
                || estimate.max_graph > min_graph[lines]
                || (start != 0 && previous[start] < 0)
            {
                continue;
            }
            let work = saturated_add(min_work[start], estimate.work);
            if previous[end] < 0 || work < min_work[end] {
                min_work[end] = work;
                previous[end] = start as i32;
            }
        }
    }
    if previous[lines] < 0 {
        // 理论上不会发生；退回普通条带顺序。
        let order = order_indices(model, by_columns, max_band.max(1), reverse);
        return DynamicBandOrder {
            order,
            widths: Vec::new(),
        };
    }
    let mut bands = Vec::new();
    let mut end = lines;
    while end > 0 {
        let start = previous[end] as usize;
        bands.push((start, end));
        end = start;
    }
    bands.reverse();
    let mut order = Vec::with_capacity(q);
    let mut widths = Vec::with_capacity(bands.len());
    for (start, end) in bands {
        widths.push(end - start);
        order.extend_from_slice(&edges[start][end - start - 1].inside);
    }
    DynamicBandOrder { order, widths }
}

fn window_order_score(model: &Model, order: &[usize]) -> (i32, f64) {
    let q = order.len();
    let mut inverse = vec![0usize; q];
    for (i, &old) in order.iter().enumerate() {
        inverse[old] = i;
    }
    let mut graph_delta = vec![0i32; q + 1];
    let mut factor_delta = vec![0i32; q + 1];
    width_estimate_from_inverse(
        model,
        &inverse,
        0,
        q,
        &mut graph_delta,
        &mut factor_delta,
        None,
    );
    let mut graph = 0i32;
    let mut factors = 0i32;
    let mut peak = 0i32;
    let mut work = 0.0f64;
    for i in 0..q {
        graph += graph_delta[i];
        factors += factor_delta[i];
        let width = 3 * graph + 2 * factors;
        peak = peak.max(width);
        work += (width as f64 / 8.0).exp2();
    }
    (peak, work)
}

fn classify_scope(
    scope: &[usize],
    inverse: &[usize],
    begin: usize,
    end: usize,
) -> (usize, bool, bool) {
    let mut mask = 0usize;
    let mut before = false;
    let mut after = false;
    for &v in scope {
        let p = inverse[v];
        if p < begin {
            before = true;
        } else if p >= end {
            after = true;
        } else {
            mask |= 1usize << (p - begin);
        }
    }
    (mask, before, after)
}

#[allow(clippy::too_many_arguments)]
fn apply_hyperedge(
    scope: &[usize],
    weight: i32,
    inverse: &[usize],
    begin: usize,
    end: usize,
    direct: &mut [i32],
    complement: &mut [i32],
    constant: &mut i32,
) {
    let (mask, before, after) = classify_scope(scope, inverse, begin, end);
    if mask == 0 && !before && !after {
        return;
    }
    *constant += weight;
    if !before {
        complement[mask] -= weight;
    }
    if !after {
        direct[mask] -= weight;
    }
}

fn refine_window_order(model: &Model, order: Vec<usize>, window: usize) -> Vec<usize> {
    let q = order.len();
    let mut order = order;
    let mut score = window_order_score(model, &order);
    for pass in 0..4 {
        let mut inverse = vec![0usize; q];
        for (i, &old) in order.iter().enumerate() {
            inverse[old] = i;
        }
        struct Block {
            begin: usize,
            width: Vec<i32>,
        }
        let mut blocks = Vec::new();
        let mut global_peak = 0i32;
        let mut begin = 0usize;
        while begin < q {
            let span = if begin == 0 && pass % 2 == 1 {
                window / 2
            } else {
                window
            };
            let end = q.min(begin + span);
            let size = 1usize << (end - begin);
            let full = size - 1;
            let mut direct = vec![0i32; size];
            let mut complement = vec![0i32; size];
            let mut constant = 0i32;
            for v in 0..q {
                if inverse[v] >= end {
                    continue;
                }
                let (mask, _, after) = classify_scope(&model.graph[v], &inverse, begin, end);
                if inverse[v] < begin {
                    constant += 3;
                    if !after {
                        direct[mask] -= 3;
                    }
                } else {
                    let self_bit = 1usize << (inverse[v] - begin);
                    direct[self_bit] += 3;
                    if !after {
                        direct[mask | self_bit] -= 3;
                    }
                }
            }
            for scope in &model.zero_scopes {
                apply_hyperedge(
                    scope,
                    3,
                    &inverse,
                    begin,
                    end,
                    &mut direct,
                    &mut complement,
                    &mut constant,
                );
            }
            for scope in &model.mine_scopes {
                apply_hyperedge(
                    scope,
                    2,
                    &inverse,
                    begin,
                    end,
                    &mut direct,
                    &mut complement,
                    &mut constant,
                );
            }
            for scope in &model.base_scopes {
                apply_hyperedge(
                    scope,
                    2,
                    &inverse,
                    begin,
                    end,
                    &mut direct,
                    &mut complement,
                    &mut constant,
                );
            }
            subset_zeta(&mut direct);
            subset_zeta(&mut complement);
            let mut block_width = vec![0i32; size];
            for mask in 0..size {
                block_width[mask] = constant + direct[mask] + complement[full ^ mask];
            }
            let mut peak = vec![i32::MAX; size];
            peak[0] = block_width[0];
            for mask in 1..size {
                let mut bits = mask;
                while bits != 0 {
                    let bit = bits & bits.wrapping_neg();
                    peak[mask] = peak[mask].min(peak[mask ^ bit].max(block_width[mask]));
                    bits &= bits - 1;
                }
            }
            global_peak = global_peak.max(peak[size - 1]);
            blocks.push(Block {
                begin,
                width: block_width,
            });
            begin = end;
        }
        let mut increments = vec![0.0f64; global_peak as usize + 1];
        for (w, value) in increments.iter_mut().enumerate() {
            *value = (w as f64 / 8.0).exp2();
        }
        let mut optimized = Vec::with_capacity(q);
        for block in &blocks {
            let size = block.width.len();
            let mut cost = vec![f64::INFINITY; size];
            let mut parent = vec![0usize; size];
            cost[0] = 0.0;
            for mask in 1..size {
                if block.width[mask] > global_peak {
                    continue;
                }
                let increment = increments[block.width[mask] as usize];
                let mut bits = mask;
                while bits != 0 {
                    let bit = bits & bits.wrapping_neg();
                    let next = cost[mask ^ bit] + increment;
                    if next < cost[mask] {
                        cost[mask] = next;
                        parent[mask] = bit;
                    }
                    bits &= bits - 1;
                }
            }
            let mut reversed = Vec::new();
            let mut mask = size - 1;
            while mask != 0 {
                let bit = parent[mask];
                if bit == 0 {
                    break;
                }
                reversed.push(order[block.begin + bit.trailing_zeros() as usize]);
                mask ^= bit;
            }
            optimized.extend(reversed.into_iter().rev());
        }
        let next_score = window_order_score(model, &optimized);
        if next_score.0 < score.0 || (next_score.0 == score.0 && next_score.1 < score.1) {
            order = optimized;
            score = next_score;
        }
    }
    order
}

fn automatic_window_size(model: &Model, order: &[usize]) -> usize {
    let q = order.len();
    if q < 8 {
        return 0;
    }
    let budget = window_order_score(model, order).1 / 4.0;
    let mut scope_items = q;
    for neighbors in &model.graph {
        scope_items += neighbors.len();
    }
    for scopes in [&model.zero_scopes, &model.mine_scopes, &model.base_scopes] {
        for scope in scopes {
            scope_items += scope.len();
        }
    }
    let mut chosen = 0usize;
    let mut window = 8usize;
    while window <= 16 && window <= q {
        let effort = 8.0 * q as f64 * ((1u64 << window) as f64)
            + 4.0 * (((q + window - 1) / window + 1) as f64) * scope_items as f64;
        if effort <= budget {
            chosen = window;
        }
        window += 1;
    }
    chosen
}

/// 选择处理顺序，返回 `(order, name)`。
///
/// `plain_only` 对应小型标准局面：只比较四个普通扫描方向，不做 smart/dynamic
/// 规划与窗口精化。
pub(super) fn choose_order(model: &Model, plain_only: bool) -> (Vec<usize>, String) {
    // 规划阶段把空区视为连通性而非覆盖因子，与必开空区的 DP 保持一致。
    let mut planning = model.clone();
    for z in 0..planning.zero_scopes.len() {
        planning.base_scopes[z].clear();
    }
    let model = &planning;
    if plain_only {
        let mut choices = Vec::new();
        for (by_columns, orientation) in [(false, "rows"), (true, "columns")] {
            for reverse in [false, true] {
                let order = order_indices(model, by_columns, 1, reverse);
                let estimate = width_estimate(model, &order);
                let name = format!("{}{}", orientation, if reverse { "-reverse" } else { "" });
                choices.push((estimate, name, order));
            }
        }
        let best = choices
            .into_iter()
            .min_by(|a, b| {
                let ka = (
                    a.0.max_total + a.0.max_graph,
                    a.0.max_total,
                    a.0.work,
                    a.1.clone(),
                );
                let kb = (
                    b.0.max_total + b.0.max_graph,
                    b.0.max_total,
                    b.0.work,
                    b.1.clone(),
                );
                ka.cmp(&kb)
            })
            .expect("at least one order");
        return (best.2, best.1);
    }

    let mut choices: Vec<(WidthEstimate, String, Vec<usize>)> = Vec::new();
    let mut standard_best = usize::MAX;
    let mut standard_estimates = Vec::new();
    for (by_columns, orientation) in [(true, "columns"), (false, "rows")] {
        for reverse in [false, true] {
            let order = order_indices(model, by_columns, 1, reverse);
            let estimate = width_estimate(model, &order);
            standard_best = standard_best.min(estimate.max_total);
            let name = format!("{}{}", orientation, if reverse { "-reverse" } else { "" });
            choices.push((estimate, name.clone(), order));
            standard_estimates.push((by_columns, orientation, reverse, estimate));
        }
    }
    for (by_columns, orientation, reverse, estimate) in standard_estimates {
        let physical_line_size = if by_columns { model.height } else { model.width };
        if physical_line_size > 20 || estimate.max_total > standard_best.saturating_add(2) {
            continue;
        }
        let order = smart_line_order_indices(model, by_columns, reverse);
        let estimate = width_estimate(model, &order);
        let name = format!(
            "{}{}-smart",
            orientation,
            if reverse { "-reverse" } else { "" }
        );
        choices.push((estimate, name, order));
    }

    let mut band_candidates = Vec::new();
    for size in candidate_band_sizes(model.height).into_iter().skip(1) {
        band_candidates.push((false, "rows", size));
    }
    for size in candidate_band_sizes(model.width).into_iter().skip(1) {
        band_candidates.push((true, "columns", size));
    }
    for (by_columns, orientation, size) in band_candidates {
        for reverse in [false, true] {
            let order = order_indices(model, by_columns, size, reverse);
            let estimate = width_estimate(model, &order);
            if standard_best >= 2 && estimate.max_total <= standard_best - 2 {
                let name = format!(
                    "{}{}-band-{}",
                    orientation,
                    if reverse { "-reverse" } else { "" },
                    size
                );
                choices.push((estimate, name, order));
            }
        }
    }
    for (by_columns, orientation) in [(true, "columns"), (false, "rows")] {
        for reverse in [false, true] {
            let dynamic = dynamic_band_order(model, by_columns, reverse);
            if dynamic.order.is_empty() && !model.candidates.is_empty() {
                continue;
            }
            let estimate = width_estimate(model, &dynamic.order);
            let mut name = format!(
                "{}{}-dynamic-",
                orientation,
                if reverse { "-reverse" } else { "" }
            );
            for (index, width) in dynamic.widths.iter().enumerate() {
                if index > 0 {
                    name.push('.');
                }
                name.push_str(&width.to_string());
            }
            choices.push((estimate, name, dynamic.order));
        }
    }

    let best = choices
        .into_iter()
        .min_by(|a, b| {
            let ka = (
                a.0.max_total + a.0.max_graph,
                a.0.max_total,
                a.0.work,
                a.1.clone(),
            );
            let kb = (
                b.0.max_total + b.0.max_graph,
                b.0.max_total,
                b.0.work,
                b.1.clone(),
            );
            ka.cmp(&kb)
        })
        .expect("at least one order");
    let window = automatic_window_size(model, &best.2);
    if window == 0 {
        return (best.2, best.1);
    }
    let refined = refine_window_order(model, best.2.clone(), window);
    let changed = refined != best.2;
    (refined, format!("{}{}", best.1, if changed { "-windows" } else { "" }))
}
