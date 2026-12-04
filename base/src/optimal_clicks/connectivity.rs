//! 连通性签名之间的粗化、精确商与合并代价。
//!
//! 对应 doms C++ 的 `connectivity_coarsens`、`connectivity_exact_quotient`
//! 与 `connectivity_merge_penalty`。签名是若干「未来可达位集」分量按分量排序后的
//! 扁平 word 序列。

pub(super) fn connectivity_coarsens(coarse: &[u64], fine: &[u64], signature_words: usize) -> bool {
    if signature_words == 1 {
        coarsens_single(coarse, fine)
    } else {
        coarsens_general(coarse, fine, signature_words)
    }
}

fn coarsens_single(coarse: &[u64], fine: &[u64]) -> bool {
    let coarse_count = coarse.len();
    let fine_count = fine.len();
    if coarse_count > fine_count {
        return false;
    }
    if coarse_count == 0 {
        return fine_count == 0;
    }

    let mut eligible = [0u64; 64];
    let mut represented = 0u64;
    for (c, &coarse_word) in coarse.iter().enumerate() {
        let mut mask = 0u64;
        for (f, &fine_word) in fine.iter().enumerate() {
            if fine_word & !coarse_word == 0 {
                mask |= 1u64 << f;
            }
        }
        eligible[c] = mask;
        represented |= mask;
    }
    let all_fine = if fine_count == 64 {
        u64::MAX
    } else {
        (1u64 << fine_count) - 1
    };
    if represented != all_fine {
        return false;
    }

    let mut fine_match = [-1i32; 64];
    for c in 0..coarse_count {
        let mut seen = 0u64;
        if !augment_single(c, &eligible, &mut seen, &mut fine_match) {
            return false;
        }
    }
    true
}

fn augment_single(
    candidate: usize,
    eligible: &[u64; 64],
    seen: &mut u64,
    fine_match: &mut [i32; 64],
) -> bool {
    let mut choices = eligible[candidate] & !*seen;
    while choices != 0 {
        let f = choices.trailing_zeros() as usize;
        let bit = 1u64 << f;
        choices &= choices - 1;
        *seen |= bit;
        if fine_match[f] < 0
            || augment_single(fine_match[f] as usize, eligible, seen, fine_match)
        {
            fine_match[f] = candidate as i32;
            return true;
        }
    }
    false
}

fn coarsens_general(coarse: &[u64], fine: &[u64], words: usize) -> bool {
    let coarse_count = coarse.len() / words;
    let fine_count = fine.len() / words;
    if coarse_count > fine_count {
        return false;
    }
    if coarse_count == 0 {
        return fine_count == 0;
    }
    let mut eligible = vec![vec![false; fine_count]; coarse_count];
    for f in 0..fine_count {
        let mut represented = false;
        for c in 0..coarse_count {
            let mut subset = true;
            for word in 0..words {
                if fine[f * words + word] & !coarse[c * words + word] != 0 {
                    subset = false;
                    break;
                }
            }
            eligible[c][f] = subset;
            represented |= subset;
        }
        if !represented {
            return false;
        }
    }
    let mut fine_match = vec![-1i32; fine_count];
    for c in 0..coarse_count {
        let mut seen = vec![false; fine_count];
        if !augment_general(c, &eligible, &mut seen, &mut fine_match) {
            return false;
        }
    }
    true
}

fn augment_general(
    candidate: usize,
    eligible: &[Vec<bool>],
    seen: &mut [bool],
    fine_match: &mut [i32],
) -> bool {
    for f in 0..seen.len() {
        if !eligible[candidate][f] || seen[f] {
            continue;
        }
        seen[f] = true;
        if fine_match[f] < 0
            || augment_general(fine_match[f] as usize, eligible, seen, fine_match)
        {
            fine_match[f] = candidate as i32;
            return true;
        }
    }
    false
}

pub(super) fn connectivity_exact_quotient(coarse: &[u64], fine: &[u64], words: usize) -> bool {
    let coarse_count = coarse.len() / words;
    let fine_count = fine.len() / words;
    if coarse_count == 0 || coarse_count >= fine_count {
        return false;
    }
    if coarse_count == 1 {
        return true;
    }
    if words == 1 && coarse_count <= 64 {
        let mut recovered = [0u64; 64];
        for &component in fine {
            let mut parent = coarse_count;
            for (c, &coarse_word) in coarse.iter().enumerate() {
                if component & !coarse_word != 0 {
                    continue;
                }
                if parent != coarse_count {
                    return false;
                }
                parent = c;
            }
            if parent == coarse_count {
                return false;
            }
            recovered[parent] |= component;
        }
        for (c, &coarse_word) in coarse.iter().enumerate() {
            if recovered[c] != coarse_word {
                return false;
            }
        }
        return true;
    }
    let mut recovered = vec![0u64; coarse.len()];
    for f in 0..fine_count {
        let mut parent = coarse_count;
        for c in 0..coarse_count {
            let mut contained = true;
            for word in 0..words {
                if fine[f * words + word] & !coarse[c * words + word] != 0 {
                    contained = false;
                    break;
                }
            }
            if !contained {
                continue;
            }
            if parent != coarse_count {
                return false;
            }
            parent = c;
        }
        if parent == coarse_count {
            return false;
        }
        for word in 0..words {
            recovered[parent * words + word] |= fine[f * words + word];
        }
    }
    recovered == coarse
}

pub(super) fn connectivity_merge_penalty(
    a: &[u64],
    b: &[u64],
    signature_words: usize,
    maximum_penalty: i32,
) -> i32 {
    if signature_words == 1 {
        merge_penalty_single(a, b, maximum_penalty)
    } else {
        merge_penalty_general(a, b, signature_words, maximum_penalty)
    }
}

fn merge_penalty_single(a: &[u64], b: &[u64], maximum_penalty: i32) -> i32 {
    let na = a.len() as i32;
    let nb = b.len() as i32;
    if na + nb > 128 {
        return i32::MAX;
    }
    let mut parent = [0i32; 128];
    for (i, value) in parent.iter_mut().enumerate().take(nb as usize) {
        *value = i as i32;
    }
    fn root(parent: &mut [i32; 128], mut v: i32) -> i32 {
        while parent[v as usize] != v {
            parent[v as usize] = parent[parent[v as usize] as usize];
            v = parent[v as usize];
        }
        v
    }
    let mut groups = nb;
    if na - groups > maximum_penalty {
        return i32::MAX;
    }
    for x in 0..na as usize {
        let mut anchor = -1i32;
        for y in 0..nb as usize {
            if a[x] & b[y] == 0 {
                continue;
            }
            let ry = root(&mut parent, y as i32);
            if anchor < 0 {
                anchor = ry;
            } else if anchor != ry {
                parent[ry as usize] = anchor;
                groups -= 1;
                if na - groups > maximum_penalty {
                    return i32::MAX;
                }
                if groups == 1 {
                    return na - 1;
                }
            }
        }
        if anchor < 0 {
            groups += 1;
        }
    }
    na - groups
}

fn merge_penalty_general(a: &[u64], b: &[u64], words: usize, maximum_penalty: i32) -> i32 {
    let na = (a.len() / words) as i32;
    let nb = (b.len() / words) as i32;
    if na + nb > 128 {
        return i32::MAX;
    }
    let mut parent = [0i32; 128];
    for (i, value) in parent.iter_mut().enumerate().take(nb as usize) {
        *value = i as i32;
    }
    fn root(parent: &mut [i32; 128], mut v: i32) -> i32 {
        while parent[v as usize] != v {
            parent[v as usize] = parent[parent[v as usize] as usize];
            v = parent[v as usize];
        }
        v
    }
    let mut groups = nb;
    if na - groups > maximum_penalty {
        return i32::MAX;
    }
    for x in 0..na as usize {
        let mut anchor = -1i32;
        for y in 0..nb as usize {
            let mut overlap = false;
            for word in 0..words {
                if a[x * words + word] & b[y * words + word] != 0 {
                    overlap = true;
                    break;
                }
            }
            if !overlap {
                continue;
            }
            let ry = root(&mut parent, y as i32);
            if anchor < 0 {
                anchor = ry;
            } else if anchor != ry {
                parent[ry as usize] = anchor;
                groups -= 1;
                if na - groups > maximum_penalty {
                    return i32::MAX;
                }
                if groups == 1 {
                    return na - 1;
                }
            }
        }
        if anchor < 0 {
            groups += 1;
        }
    }
    na - groups
}

/// 两个签名是否有相同的未来可达并集（逐 word 列）。
pub(super) fn same_union(a: &[u64], b: &[u64], words: usize) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for word in 0..words {
        let mut union_a = 0u64;
        let mut union_b = 0u64;
        let mut offset = word;
        while offset < a.len() {
            union_a |= a[offset];
            union_b |= b[offset];
            offset += words;
        }
        if union_a != union_b {
            return false;
        }
    }
    true
}
