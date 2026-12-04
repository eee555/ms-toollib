//! 局面模型、候选格关系与候选归约。
//!
//! 这一部分对应 doms C++ 实现中的 `build_model`、`ordered_model`、
//! `restricted_model`、`candidate_relations`、`swap_dominated_candidate`、
//! `left_click_dominated_candidate` 与 `reduce_candidates`。

const DIRS: [(i32, i32); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

/// 局面模型。候选格编号与 DOMS 保持一致：所有安全且带数字的格子。
#[derive(Clone, Debug)]
pub(super) struct Model {
    pub(super) height: usize,
    pub(super) width: usize,
    /// 每个格子的数字，雷为 -1。仅建模阶段使用，保留以对照 C++ 结构。
    #[allow(dead_code)]
    pub(super) numbers: Vec<i8>,
    /// 空（0）区域，按首个格子坐标排序。仅建模阶段使用。
    #[allow(dead_code)]
    pub(super) zeros: Vec<Vec<usize>>,
    /// 非零且不与空区域相邻的数字格（3BV 单元的代表格）。仅建模阶段使用。
    #[allow(dead_code)]
    pub(super) singleton_units: Vec<usize>,
    /// 候选格对应的棋盘格编号。
    pub(super) candidates: Vec<usize>,
    /// 棋盘格 -> 候选格编号，非候选为 -1。仅建模阶段使用。
    #[allow(dead_code)]
    pub(super) candidate_index: Vec<i32>,
    /// 候选格之间的直接相邻关系。
    pub(super) graph: Vec<Vec<usize>>,
    /// 每个空区域边界上的候选格。
    pub(super) zero_scopes: Vec<Vec<usize>>,
    pub(super) mine_cells: Vec<usize>,
    /// 每个雷周围的候选格。
    pub(super) mine_scopes: Vec<Vec<usize>>,
    /// 3BV 单元对应的候选格集合（空区域边界或孤立数字）。
    pub(super) base_scopes: Vec<Vec<usize>>,
}

impl Model {
    pub(super) fn three_bv(&self) -> usize {
        self.base_scopes.len()
    }
    pub(super) fn mine_count(&self) -> usize {
        self.mine_cells.len()
    }
}

fn neighbors(cell: usize, height: usize, width: usize) -> Vec<usize> {
    let r = (cell / width) as i32;
    let c = (cell % width) as i32;
    let mut out = Vec::with_capacity(8);
    for (dr, dc) in DIRS {
        let nr = r + dr;
        let nc = c + dc;
        if nr >= 0 && nr < height as i32 && nc >= 0 && nc < width as i32 {
            out.push(nr as usize * width + nc as usize);
        }
    }
    out
}

pub(super) fn build_model(height: usize, width: usize, mines: &[bool]) -> Model {
    let cells = height * width;
    let mut numbers = vec![-1i8; cells];
    for cell in 0..cells {
        if mines[cell] {
            continue;
        }
        let mut number = 0i8;
        for other in neighbors(cell, height, width) {
            if mines[other] {
                number += 1;
            }
        }
        numbers[cell] = number;
    }

    // 空（0）区域的连通块。
    let mut unseen_zero: Vec<bool> = (0..cells).map(|c| numbers[c] == 0).collect();
    let mut zeros: Vec<Vec<usize>> = Vec::new();
    for start in 0..cells {
        if !unseen_zero[start] {
            continue;
        }
        unseen_zero[start] = false;
        let mut component = Vec::new();
        let mut stack = vec![start];
        while let Some(cell) = stack.pop() {
            component.push(cell);
            for other in neighbors(cell, height, width) {
                if unseen_zero[other] {
                    unseen_zero[other] = false;
                    stack.push(other);
                }
            }
        }
        component.sort_unstable();
        zeros.push(component);
    }
    zeros.sort_unstable_by_key(|component| component[0]);

    let mut adjacent_to_zero = vec![false; cells];
    for component in &zeros {
        for &zero in component {
            for other in neighbors(zero, height, width) {
                if !mines[other] {
                    adjacent_to_zero[other] = true;
                }
            }
        }
    }

    let mut singleton_units = Vec::new();
    let mut candidates = Vec::new();
    let mut mine_cells = Vec::new();
    for cell in 0..cells {
        if numbers[cell] > 0 && !adjacent_to_zero[cell] {
            singleton_units.push(cell);
        }
        if numbers[cell] > 0 {
            candidates.push(cell);
        }
        if mines[cell] {
            mine_cells.push(cell);
        }
    }

    let mut candidate_index = vec![-1i32; cells];
    for (i, &cell) in candidates.iter().enumerate() {
        candidate_index[cell] = i as i32;
    }

    let mut graph = vec![Vec::new(); candidates.len()];
    for (i, &cell) in candidates.iter().enumerate() {
        let mut edges = Vec::with_capacity(8);
        for other_cell in neighbors(cell, height, width) {
            let j = candidate_index[other_cell];
            if j >= 0 && j as usize != i {
                edges.push(j as usize);
            }
        }
        edges.sort_unstable();
        edges.dedup();
        graph[i] = edges;
    }

    let mut zero_scopes = Vec::with_capacity(zeros.len());
    for component in &zeros {
        let mut boundary = Vec::new();
        for &zero in component {
            for cell in neighbors(zero, height, width) {
                let candidate = candidate_index[cell];
                if candidate >= 0 {
                    boundary.push(candidate as usize);
                }
            }
        }
        boundary.sort_unstable();
        boundary.dedup();
        zero_scopes.push(boundary);
    }

    let mut mine_scopes = Vec::with_capacity(mine_cells.len());
    for &mine in &mine_cells {
        let mut scope = Vec::with_capacity(8);
        for cell in neighbors(mine, height, width) {
            let candidate = candidate_index[cell];
            if candidate >= 0 {
                scope.push(candidate as usize);
            }
        }
        scope.sort_unstable();
        mine_scopes.push(scope);
    }

    let mut base_scopes = Vec::with_capacity(zeros.len() + singleton_units.len());
    base_scopes.extend(zero_scopes.iter().cloned());
    for &cell in &singleton_units {
        let mut scope = vec![candidate_index[cell] as usize];
        for other in neighbors(cell, height, width) {
            let candidate = candidate_index[other];
            if candidate >= 0 {
                scope.push(candidate as usize);
            }
        }
        scope.sort_unstable();
        scope.dedup();
        base_scopes.push(scope);
    }

    Model {
        height,
        width,
        numbers,
        zeros,
        singleton_units,
        candidates,
        candidate_index,
        graph,
        zero_scopes,
        mine_cells,
        mine_scopes,
        base_scopes,
    }
}

/// 按照给定顺序重排候选格编号。`order[new] = old`。
pub(super) fn ordered_model(model: &Model, order: &[usize]) -> Model {
    let q = order.len();
    let mut inverse = vec![0usize; q];
    let mut candidates = Vec::with_capacity(q);
    for (next, &old) in order.iter().enumerate() {
        inverse[old] = next;
        candidates.push(model.candidates[old]);
    }
    let mut graph = vec![Vec::new(); q];
    for (next, &old) in order.iter().enumerate() {
        let mut edges: Vec<usize> = model.graph[old].iter().map(|&o| inverse[o]).collect();
        edges.sort_unstable();
        graph[next] = edges;
    }
    let remap = |scopes: &[Vec<usize>]| -> Vec<Vec<usize>> {
        scopes
            .iter()
            .map(|scope| {
                let mut next: Vec<usize> = scope.iter().map(|&v| inverse[v]).collect();
                next.sort_unstable();
                next
            })
            .collect()
    };
    Model {
        height: model.height,
        width: model.width,
        numbers: Vec::new(),
        zeros: Vec::new(),
        singleton_units: Vec::new(),
        candidates,
        candidate_index: Vec::new(),
        graph,
        zero_scopes: remap(&model.zero_scopes),
        mine_cells: Vec::new(),
        mine_scopes: remap(&model.mine_scopes),
        base_scopes: remap(&model.base_scopes),
    }
}

/// 仅保留 `keep` 标记的候选格；空的因子作用域会被保留。
pub(super) fn restricted_model(model: &Model, keep: &[bool]) -> Model {
    let old_q = model.candidates.len();
    let mut old_to_new = vec![-1i64; old_q];
    let mut retained = Vec::new();
    for old in 0..old_q {
        if keep[old] {
            old_to_new[old] = retained.len() as i64;
            retained.push(old);
        }
    }
    let mut candidates = Vec::with_capacity(retained.len());
    for &old in &retained {
        candidates.push(model.candidates[old]);
    }
    let mut graph = vec![Vec::new(); retained.len()];
    for (next, &old) in retained.iter().enumerate() {
        let mut edges = Vec::new();
        for &old_other in &model.graph[old] {
            let mapped = old_to_new[old_other];
            if mapped >= 0 {
                edges.push(mapped as usize);
            }
        }
        graph[next] = edges;
    }
    let restrict_scopes = |scopes: &[Vec<usize>]| -> Vec<Vec<usize>> {
        scopes
            .iter()
            .map(|scope| {
                scope
                    .iter()
                    .filter_map(|&old| {
                        let mapped = old_to_new[old];
                        if mapped >= 0 {
                            Some(mapped as usize)
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect()
    };
    Model {
        height: model.height,
        width: model.width,
        numbers: Vec::new(),
        zeros: Vec::new(),
        singleton_units: Vec::new(),
        candidates,
        candidate_index: Vec::new(),
        graph,
        zero_scopes: restrict_scopes(&model.zero_scopes),
        mine_cells: Vec::new(),
        mine_scopes: restrict_scopes(&model.mine_scopes),
        base_scopes: restrict_scopes(&model.base_scopes),
    }
}

struct CandidateRelations {
    propagation: Vec<Vec<u64>>,
    mine_factors: Vec<Vec<u64>>,
    base_factors: Vec<Vec<u64>>,
}

fn candidate_relations(model: &Model) -> CandidateRelations {
    let q = model.candidates.len();
    let candidate_words = (q + 63) / 64;
    let mine_words = (model.mine_scopes.len() + 63) / 64;
    let base_words = (model.base_scopes.len() + 63) / 64;
    let mut relations = CandidateRelations {
        propagation: vec![vec![0u64; candidate_words]; q],
        mine_factors: vec![vec![0u64; mine_words]; q],
        base_factors: vec![vec![0u64; base_words]; q],
    };
    let mut connect = |a: usize, b: usize| {
        if a == b {
            return;
        }
        relations.propagation[a][b / 64] |= 1u64 << (b % 64);
        relations.propagation[b][a / 64] |= 1u64 << (a % 64);
    };
    for candidate in 0..q {
        for &other in &model.graph[candidate] {
            connect(candidate, other);
        }
    }
    // 每个空区域边界构成一个团。
    let mut opening_members = vec![0u64; candidate_words];
    for scope in &model.zero_scopes {
        opening_members.iter_mut().for_each(|w| *w = 0);
        for &candidate in scope {
            opening_members[candidate / 64] |= 1u64 << (candidate % 64);
        }
        for &candidate in scope {
            for word in 0..candidate_words {
                relations.propagation[candidate][word] |= opening_members[word];
            }
        }
    }
    for candidate in 0..q {
        relations.propagation[candidate][candidate / 64] &= !(1u64 << (candidate % 64));
    }
    for (factor, scope) in model.mine_scopes.iter().enumerate() {
        for &candidate in scope {
            relations.mine_factors[candidate][factor / 64] |= 1u64 << (factor % 64);
        }
    }
    for (factor, scope) in model.base_scopes.iter().enumerate() {
        for &candidate in scope {
            relations.base_factors[candidate][factor / 64] |= 1u64 << (factor % 64);
        }
    }
    relations
}

fn bits_subset(subset: &[u64], superset: &[u64]) -> bool {
    subset.iter().zip(superset).all(|(a, b)| a & !b == 0)
}

fn swap_dominated_candidate(relations: &CandidateRelations, victim: usize, replacement: usize) -> bool {
    if victim == replacement {
        return false;
    }
    if relations.propagation[victim][replacement / 64] & (1u64 << (replacement % 64)) == 0 {
        return false;
    }
    if !bits_subset(
        &relations.base_factors[victim],
        &relations.base_factors[replacement],
    ) {
        return false;
    }
    if !bits_subset(
        &relations.mine_factors[replacement],
        &relations.mine_factors[victim],
    ) {
        return false;
    }
    for word in 0..relations.propagation[victim].len() {
        let mut needed = relations.propagation[victim][word];
        if word == replacement / 64 {
            needed &= !(1u64 << (replacement % 64));
        }
        if needed & !relations.propagation[replacement][word] != 0 {
            return false;
        }
    }
    true
}

/// 左键支配的证书搜索。
///
/// 设 `X` 为候选格 `v` 已选中的传播邻居。删除 `v` 会少一次双击；若 `X` 为空，
/// 还会少一次起手左键，否则至多把连通块拆成 `cc(G[X])` 个。每个连通块取一个
/// 代表得到一个独立集 `I`，于是删除 `v` 的最坏增量不超过
///
/// `bases(v) - 2 - private_mines(v) + |I| - bases_hit(I)`。
///
/// 下面的分支定界在该式上搜索独立集；最大值为非正即证明 `v` 可以删除。
fn left_click_dominated_candidate(
    relations: &CandidateRelations,
    candidate: usize,
    private_mine_counts: &[i32],
    adjacent: &mut Vec<usize>,
    base_ids: &mut Vec<usize>,
) -> bool {
    adjacent.clear();
    for (word, &bits) in relations.propagation[candidate].iter().enumerate() {
        let mut neighbors = bits;
        while neighbors != 0 {
            adjacent.push(word * 64 + neighbors.trailing_zeros() as usize);
            neighbors &= neighbors - 1;
        }
    }
    if adjacent.len() > 63 {
        return false;
    }

    base_ids.clear();
    for (word, &bits) in relations.base_factors[candidate].iter().enumerate() {
        let mut bases = bits;
        while bases != 0 {
            base_ids.push(word * 64 + bases.trailing_zeros() as usize);
            bases &= bases - 1;
        }
    }
    if base_ids.len() > 63 {
        return false;
    }
    let threshold = 2 + private_mine_counts[candidate] - base_ids.len() as i32;
    if threshold < 0 {
        return false;
    }

    let degree = adjacent.len();
    let mut local_edges = vec![0u64; degree];
    let mut local_base_hits = vec![0u64; degree];
    for i in 0..degree {
        for j in 0..degree {
            if relations.propagation[adjacent[i]][adjacent[j] / 64] & (1u64 << (adjacent[j] % 64)) != 0 {
                local_edges[i] |= 1u64 << j;
            }
        }
        for (b, &factor) in base_ids.iter().enumerate() {
            if relations.base_factors[adjacent[i]][factor / 64] & (1u64 << (factor % 64)) != 0 {
                local_base_hits[i] |= 1u64 << b;
            }
        }
    }

    struct Search<'a> {
        edges: &'a [u64],
        base_hits: &'a [u64],
        threshold: i32,
        best: i32,
        exceeds: bool,
    }

    impl Search<'_> {
        fn run(&mut self, available: u64, chosen: i32, covered: u64) {
            if self.exceeds {
                return;
            }
            self.best = self.best.max(chosen - covered.count_ones() as i32);
            if self.best > self.threshold {
                self.exceeds = true;
                return;
            }
            let optimistic = chosen + available.count_ones() as i32 - covered.count_ones() as i32;
            if optimistic <= self.best || available == 0 {
                return;
            }
            // 选择当前可用集合中度数最大的枢轴。
            let mut pivot = available.trailing_zeros();
            let mut pivot_degree = -1i32;
            let mut scan = available;
            while scan != 0 {
                let vertex = scan.trailing_zeros();
                scan &= scan - 1;
                let degree_now = (self.edges[vertex as usize] & available).count_ones() as i32;
                if degree_now > pivot_degree {
                    pivot = vertex;
                    pivot_degree = degree_now;
                }
            }
            let pivot_bit = 1u64 << pivot;
            self.run(
                available & !pivot_bit & !self.edges[pivot as usize],
                chosen + 1,
                covered | self.base_hits[pivot as usize],
            );
            self.run(available & !pivot_bit, chosen, covered);
        }
    }

    let all = if degree == 0 {
        0
    } else if degree == 64 {
        u64::MAX
    } else {
        (1u64 << degree) - 1
    };
    let mut search = Search {
        edges: &local_edges,
        base_hits: &local_base_hits,
        threshold,
        best: 0,
        exceeds: false,
    };
    search.run(all, 0, 0);
    !search.exceeds
}

pub(super) struct ReductionResult {
    pub(super) model: Model,
}

pub(super) fn reduce_candidates(original: &Model) -> ReductionResult {
    let mut model = original.clone();
    loop {
        let q = model.candidates.len();
        let relations = candidate_relations(&model);
        let mut keep = vec![true; q];
        let mut removed = 0usize;
        for victim in 0..q {
            for replacement in 0..q {
                if keep[replacement] && swap_dominated_candidate(&relations, victim, replacement) {
                    keep[victim] = false;
                    removed += 1;
                    break;
                }
            }
        }
        if removed > 0 {
            model = restricted_model(&model, &keep);
            continue;
        }
        let mut private_mine_counts = vec![0i32; q];
        for scope in &model.mine_scopes {
            if scope.len() == 1 {
                private_mine_counts[scope[0]] += 1;
            }
        }
        let mut adjacent = Vec::new();
        let mut base_ids = Vec::new();
        let mut removed = 0usize;
        for candidate in 0..q {
            if left_click_dominated_candidate(
                &relations,
                candidate,
                &private_mine_counts,
                &mut adjacent,
                &mut base_ids,
            ) {
                keep[candidate] = false;
                removed += 1;
            }
        }
        if removed == 0 {
            break;
        }
        model = restricted_model(&model, &keep);
    }
    ReductionResult { model }
}
