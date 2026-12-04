//! optimal clicks（DOMS）指标。
//!
//! 定义来自 doms（Deterministically Optimal Minesweeper Solver）：在全部雷位置已知时，
//! 求清空局面的最短点击序列；本函数返回该序列的长度，即 optimal clicks。
//! 上游 [qqwref/doms](https://github.com/qqwref/doms) 的对应字段为 `optimal_clicks`。
//!
//! 本模块逐结构翻译自上游 C++ 优化版 `minesweeper_chord_dp.cpp`，保留以下结构：
//!
//! 1. 零区归一化：空区从 base factor 移除，改为在首个候选格处无条件进入的连通分量，
//!    进入时减一、未与其他分量合并时通过闭合代价加一收回。
//! 2. 跨签名支配：按未来可达并集分桶，先做同签名精确支配，再做连通性粗化支配与
//!    带代价补偿的合并支配；不设比较预算。
//! 3. 左键支配预处理与放宽的 swap 支配。
//! 4. 兄弟分支条件剪枝：skip/take 两个后继的连通性代价差可直接证明某一支被支配。
//! 5. smart line order、dynamic band DP 与窗口精化。
//!
//! 只计算 optimal clicks，不构造回放动作。

mod bits;
mod connectivity;
mod dominance;
mod dp;
mod model;
mod order;
mod table;

use crate::safe_board::BoardSize;

/// 计算已知全部雷位置时，清空局面所需的 optimal clicks。
///
/// 定义来自 doms（Deterministically Optimal Minesweeper Solver），对应上游
/// [qqwref/doms](https://github.com/qqwref/doms) 的 `optimal_clicks` 字段：
/// 在全部雷位置已知时，清空局面的最短点击序列长度。
///
/// # 参数
/// - `board`: 真实局面。`-1`（或任意负数）代表雷，`0`~`8` 代表数字。
///   数字会依据雷的位置重新计算，因此传入的数字不要求正确。
///
/// # 返回值
/// optimal clicks。空局面（没有安全格）返回 0。
pub fn cal_optimal_clicks<T>(board: &T) -> usize
where
    T: std::ops::Index<usize> + BoardSize,
    T::Output: std::ops::Index<usize, Output = i32>,
{
    let row = board.get_row();
    if row == 0 {
        return 0;
    }
    let column = board.get_column();
    if column == 0 {
        return 0;
    }
    let mut mines = vec![false; row * column];
    let mut mine_count = 0usize;
    for r in 0..row {
        for c in 0..column {
            if board[r][c] < 0 {
                mines[r * column + c] = true;
                mine_count += 1;
            }
        }
    }
    if mine_count == row * column {
        return 0;
    }
    let model = model::build_model(row, column, &mines);
    dp::solve(&model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_boards() {
        // 空局面：一次左键。
        let board = vec![vec![0; 3]; 2];
        assert_eq!(cal_optimal_clicks(&board), 1);
        // 全是雷。
        let board = vec![vec![-1; 2]; 2];
        assert_eq!(cal_optimal_clicks(&board), 0);
        // 2×2 单雷：三个安全格都紧邻雷，需要 3 次点击。
        let board = vec![vec![-1, 0], vec![0, 0]];
        assert_eq!(cal_optimal_clicks(&board), 3);
        // 3×3 单雷：存在连通的空区，一次点击展开全盘。
        let board = vec![vec![-1, 0, 0], vec![0, 0, 0], vec![0, 0, 0]];
        assert_eq!(cal_optimal_clicks(&board), 1);
    }
}
