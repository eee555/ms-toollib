use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::wrap_pyfunction;
// use pyo3::PyTraverseError;
// use pyo3::class::basic::PyObjectProtocol;
// use std::cmp::{max, min};

// 发布pypi步骤：
// 1. 修改pyproject.toml版本号
// 2. 打tag，工作流直接发布

// 开发文档：https://pyo3.rs/latest/

use ms_toollib_original::*;
mod board;
pub use board::{PyMinesweeperBoard, PySafeMinesweeperBoard};

mod gameboard;
pub use gameboard::{PyBoard, PyGameBoard};

mod base_video;
pub use base_video::{
    PyBaseVideo, PyKeyDynamicParams, PyLivePluckSnapshot, PySafeBoard, PySafeBoardRow, PyVideoActionStateRecorder,
};

// mod avf_video;
// pub use avf_video::PyAvfVideo;

// mod evf_video;
// pub use evf_video::PyEvfVideo;

// mod mvf_video;
// pub use mvf_video::PyMvfVideo;

// mod rmv_video;
// pub use rmv_video::PyRmvVideo;

mod videos;
pub use videos::{AvfVideo, EvfVideo, MvfVideo, PyValidityReport, RmvVideo};

mod evfs;
pub use evfs::{PyEvfs, PyEvfsCell};

// pip install maturin
// maturin publish --manylinux 2014

/// 根据游戏局面生成不分段的 0-1 方程组。输入必须是合法的游戏局面；只有 1–8 的数字且周围存在未打开格（10）时才生成方程，11 视为已标雷并从常数项中扣除，10 为变量。
///
/// Build the unfragmented 0-1 equation system for a game board. The input must be a valid game board. A row is generated only for a numbered cell (1–8) adjacent to at least one unopened cell (10); 11 is treated as a flagged mine and subtracted from the constant, while 10 cells are variables.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先；0–8 为已打开数字，10 为未打开，11 为已标雷。Row-major game board; 0–8 opened numbers, 10 unopened, 11 flagged mine.
///
/// # 返回值 / Returns
/// `(matrix_a, matrix_x, matrix_b)`：系数矩阵、变量坐标 `(row, column)`、剩余雷数常数。Coefficient rows, variable coordinates, and remaining-mine constants.
///
/// # 备注 / Notes
/// 这是不分段的低级接口；矩阵行可能重复。This is the low-level, unfragmented interface; rows may repeat.
#[pyfunction]
#[pyo3(
    name = "refresh_matrix",
    signature = (game_board)
)]
fn py_refresh_matrix(
    game_board: Vec<Vec<i32>>,
) -> PyResult<(Vec<Vec<i32>>, Vec<(usize, usize)>, Vec<i32>)> {
    Ok(refresh_matrix(&game_board))
}

/// 根据游戏局面生成分段方程组。输入必须是合法游戏局面；可以标雷，但必须标对，不能标错。
///
/// Build the segmented equation system for a game board. The input must be valid; flags are allowed but must all be correct.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(a_mats, xs, bs, inside_cell, is_minenum)`：分段后的系数矩阵、变量坐标、常数向量、不与任何数字相邻的未知格数、已标雷数。Segmented coefficient matrices, variable coordinates, constants, the number of unopened cells not adjacent to any number, and the number of flagged mines.
///
/// # 备注 / Notes
/// 每个矩阵的行可能重复；低级接口，通常供判雷/概率函数使用。Rows may repeat; this low-level interface is mainly used by solvers and probability functions.
#[pyfunction]
#[pyo3(
    name = "refresh_matrixs",
    signature = (game_board)
)]
fn py_refresh_matrixs(
    game_board: Vec<Vec<i32>>,
) -> PyResult<(
    Vec<Vec<Vec<i32>>>,
    Vec<Vec<(usize, usize)>>,
    Vec<Vec<i32>>,
    usize,
    usize,
)> {
    Ok(refresh_matrixs(&game_board))
}

/// 在分段方程组的基础上，按未知区域的连通关系把段合并成块。输入必须是合法游戏局面。
///
/// Group the segmented equations into blocks according to the connectivity of unknown regions. The input must be a valid game board.
///
/// # 参数 / Parameters
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(a_matses, xses, bses)`：三层嵌套结构，第一层为块，第二层为段，第三层为系数矩阵/变量坐标/常数。Three nested levels: blocks, segments, and coefficient matrices/variable coordinates/constants.
///
/// # 备注 / Notes
/// 只有一个段时直接返回一个块。Returns a single block when there is only one segment.
#[pyfunction]
#[pyo3(name = "refresh_matrixses")]
fn py_refresh_matrixses(
    board_of_game: Vec<Vec<i32>>,
) -> PyResult<(
    Vec<Vec<Vec<Vec<i32>>>>,
    Vec<Vec<Vec<(usize, usize)>>>,
    Vec<Vec<Vec<i32>>>,
)> {
    Ok(refresh_matrixses(&board_of_game))
}

/// 计算真实局面中 0 的 8 连通区域数（OP / openings）。
///
/// Count the number of 8-connected regions of zeros (openings) in a true board.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先；0 为空，1–8 为数字，负数表示雷。Row-major true board; 0 empty, 1–8 numbers, negative values are mines.
///
/// # 返回值 / Returns
/// 0 的 8 连通区域数；没有 0 时返回 0。Number of 8-connected zero regions; returns 0 if there is no zero.
///
/// # 备注 / Notes
/// OP 不是 3BV；3BV 还需要加上不邻接 0 的非零安全格。OP is not 3BV; 3BV also includes nonzero safe cells not adjacent to a zero.
#[pyfunction]
#[pyo3(
    name = "cal_op",
    signature = (board)
)]
fn py_cal_op(board: Vec<Vec<i32>>) -> PyResult<usize> {
    Ok(cal_op(&board))
}

/// 通用标准埋雷引擎：起手位置不是雷，其余位置的雷在剩余格子中均匀分布。
///
/// Standard mine layer: the opening cell is never a mine, and the remaining mines are uniformly distributed over all other cells.
///
/// # 参数 / Parameters
/// - `row`: 局面行数。Number of rows.
/// - `column`: 局面列数。Number of columns.
/// - `mine_num`: 雷数。Number of mines.
/// - `x0`: 起手位置的行。Opening row.
/// - `y0`: 起手位置的列。Opening column.
///
/// # 返回值 / Returns
/// 二维真实局面：0 为空，1–8 为数字，-1 为雷。A 2-D true board: 0 empty, 1–8 numbers, -1 mines.
///
/// # 示例 / Example
/// ```python
/// import ms_toollib as ms
/// board = ms.laymine(16, 30, 99, 0, 0)
/// ```
#[pyfunction]
#[pyo3(name = "laymine", signature = (row, column, mine_num, x0, y0))]
fn py_laymine(
    row: usize,
    column: usize,
    mine_num: usize,
    x0: usize,
    y0: usize,
) -> PyResult<Vec<Vec<i32>>> {
    Ok(laymine(row, column, mine_num, x0, y0))
}

/// 计算真实局面的 3BV：0 的 8 连通区域数（OP）加上不邻接 0 的非零安全格数。
///
/// Compute the 3BV of a true board: the number of 8-connected zero regions (OP) plus the number of nonzero safe cells not adjacent to any zero.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先；0 为空，1–8 为数字，负数表示雷。Row-major true board; 0 empty, 1–8 numbers, negative values are mines.
///
/// # 返回值 / Returns
/// 3BV，单位为“点击单元”数。3BV in click units.
#[pyfunction]
#[pyo3(
    name = "cal_bbbv",
    signature = (board)
)]
fn py_cal_bbbv(board: Vec<Vec<i32>>) -> PyResult<usize> {
    Ok(cal_bbbv(&board))
}

/// 计算已知全部雷位置时，清空局面所需的 optimal clicks。
///
/// Compute the optimal clicks needed to clear a board when every mine position is known.
///
/// 定义来自 doms（Deterministically Optimal Minesweeper Solver），对应上游
/// [qqwref/doms](https://github.com/qqwref/doms) 的 `optimal_clicks` 字段：
/// 在全部雷位置已知时，清空局面的最短点击序列长度。
///
/// The metric is defined by doms (Deterministically Optimal Minesweeper Solver) and corresponds to the `optimal_clicks` field of [qqwref/doms](https://github.com/qqwref/doms): the length of the shortest click sequence that clears a fully known board.
///
/// 设 `S` 为双击打开的带数字格子集合，则点击数为
/// `|S| + 与 S 相邻的雷数 + S 的连通块数 + 未被 S 覆盖的 3BV 单元数`。
/// 传播连接既包括直接相邻，也包括同一个空（0）区域边界。
///
/// Let `S` be the set of numbered cells opened by chords. The cost is `|S| + mines adjacent to S + connected components of S + 3BV units not covered by S`, where propagation includes direct adjacency and shared zero-region boundaries.
///
/// 注意：使用精确的前沿动态规划实现（与 doms 优化版一致），高级局面通常为毫秒级；
/// 极端局面仍可能达到秒级。
///
/// This is an exact frontier dynamic program; Expert boards are usually solved in milliseconds, while extreme boards may take seconds.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先；-1（或任意负数）代表雷，0–8 代表数字，数字会依据雷的位置重新计算。Row-major true board; negative values are mines, 0–8 are numbers (recomputed from mine positions).
///
/// # 返回值 / Returns
/// optimal clicks（整数）。没有安全格时返回 0。Optimal click count; returns 0 when there is no safe cell.
///
/// # 示例 / Example
/// ```python
/// import ms_toollib as ms
/// print(ms.cal_optimal_clicks([[-1, 0, 0], [0, 0, 0], [0, 0, 0]]))  # 1
/// ```
#[pyfunction]
#[pyo3(
    name = "cal_optimal_clicks",
    signature = (board)
)]
fn py_cal_optimal_clicks(board: Vec<Vec<i32>>) -> PyResult<usize> {
    Ok(cal_optimal_clicks(&board))
}

/// 计算真实局面的 Greedy ZiNi（确定性贪心算法）。每轮选择 premium 最高的未打开格，对其标雷并 chord，重复到结束。
///
/// Compute Greedy ZiNi for a true board. Each round selects the unopened cell with the highest premium, flags it, and chords, until the board is finished.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先；0 为空，1–8 为数字，负数表示雷。Row-major true board; 0 empty, 1–8 numbers, negative values are mines.
///
/// # 返回值 / Returns
/// ZiNi 值（整数）。The ZiNi value as an integer.
#[pyfunction]
#[pyo3(
    name = "cal_zini",
    signature = (board)
)]
fn py_cal_zini(board: Vec<Vec<i32>>) -> PyResult<usize> {
    Ok(cal_zini(&board))
}

/// 计算真实局面的 Human ZiNi（模拟人工操作）：先点开所有 opening，再在已打开格上按 premium 标雷/chord。
///
/// Compute Human ZiNi for a true board: open all openings first, then flag/chord on opened cells by premium.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先。Row-major true board.
///
/// # 返回值 / Returns
/// Human ZiNi 值（整数）。The Human ZiNi value as an integer.
#[pyfunction]
#[pyo3(
    name = "cal_hzini",
    signature = (board)
)]
fn py_cal_hzini(board: Vec<Vec<i32>>) -> PyResult<usize> {
    Ok(cal_hzini(&board))
}

/// 计算真实局面的 Random ZiNi：进行 `loop_count` 轮随机化，每轮在 premium 最高的格子中随机选择，返回所有轮次的最小值。
///
/// Compute Random ZiNi for a true board: run `loop_count` randomized rounds, choose randomly among the highest-premium cells each round, and return the minimum over all rounds.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先。Row-major true board.
/// - `loop_count`: 随机轮数，默认 100。Number of randomized rounds; default 100.
///
/// # 返回值 / Returns
/// 各轮 ZiNi 的最小值。Minimum ZiNi over all rounds.
///
/// # 边界 / Edge cases
/// `loop_count` 应为正数；传 0 不会执行任何轮次，返回平台相关的 `usize` 最大值。`loop_count` should be positive; passing 0 performs no rounds and returns the platform's maximum `usize`.
#[pyfunction]
#[pyo3(
    name = "cal_rzini",
    signature = (board, loop_count = 100)
)]
fn py_cal_rzini(board: Vec<Vec<i32>>, loop_count: usize) -> PyResult<usize> {
    Ok(cal_rzini(&board, loop_count))
}

/// 双集合判雷引擎（低级接口）。输入分段矩阵和游戏局面，会就地修改矩阵与局面，把确定的是雷/非雷标为 11/12，并维护、重新分段矩阵。
///
/// Two-set deduction engine (low-level). It mutates the segmented matrices and the game board, marks determined mines/safe cells as 11/12, and maintains/re-segments the matrices.
///
/// # 参数 / Parameters
/// - `a_mats`, `xs`, `bs`: 由 `refresh_matrixs` 得到的分段矩阵、变量坐标和常数。Segmented matrices, variable coordinates, and constants from `refresh_matrixs`.
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(a_mats, xs, bs, board_of_game, not_mine, is_mine)`；最后两项是 `(row, column)` 坐标列表。The first four are the updated matrices/board; the last two are safe/mine coordinate lists.
///
/// # 异常 / Raises
/// `PyRuntimeError`: 局面矛盾或无解时（Rust 侧错误码）。When the board is contradictory or unsolvable (Rust error code).
#[pyfunction]
#[pyo3(name = "solve_minus")]
fn py_solve_minus(
    mut a_mats: Vec<Vec<Vec<i32>>>,
    mut xs: Vec<Vec<(usize, usize)>>,
    mut bs: Vec<Vec<i32>>,
    mut board_of_game: Vec<Vec<i32>>,
) -> PyResult<(
    Vec<Vec<Vec<i32>>>,
    Vec<Vec<(usize, usize)>>,
    Vec<Vec<i32>>,
    Vec<Vec<i32>>,
    Vec<(usize, usize)>,
    Vec<(usize, usize)>,
)> {
    let not;
    let is;
    let t = solve_minus(&mut a_mats, &mut xs, &mut bs, &mut board_of_game);
    match t {
        Ok(aa) => {
            not = aa.0;
            is = aa.1;
        }
        Err(code) => return Err(PyErr::new::<PyRuntimeError, _>(format!("code: {}.", code))),
    };
    Ok((a_mats, xs, bs, board_of_game, not, is))
}

/// 根据真实局面和左击位置刷新游戏局面。0 的 8 连通区域会递归展开；踩到雷标 15；若踩雷，标错的 11 改为 14；12 当作未打开处理。
///
/// Refresh a game board from a true board and clicked positions. Zero regions are opened recursively; a clicked mine is marked 15; on loss, incorrect 11 flags are changed to 14; 12 is treated as unopened.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先。Row-major true board.
/// - `board_of_game`: 待刷新的游戏局面。Game board to update.
/// - `clicked_poses`: 左击坐标列表 `(row, column)`。Left-click coordinates.
///
/// # 返回值 / Returns
/// 更新后的游戏局面。The updated game board.
#[pyfunction]
#[pyo3(name = "refresh_board")]
fn py_refresh_board(
    board: Vec<Vec<i32>>,
    mut board_of_game: Vec<Vec<i32>>,
    clicked_poses: Vec<(usize, usize)>,
) -> PyResult<Vec<Vec<i32>>> {
    refresh_board(&board, &mut board_of_game, clicked_poses);
    Ok(board_of_game)
}

/// 对游戏局面依次运行单集合、双集合和枚举判雷，返回 `(更新后的局面, 非雷坐标, 是雷坐标)`。局面可以含已标雷，但不能标错；确定结果会写入局面的 11/12。
///
/// Run direct, two-set, and enumeration deduction on a game board and return `(updated board, safe coordinates, mine coordinates)`. Flags are allowed but must be correct; determined cells are written as 11/12.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(board_of_game, not_mine, is_mine)`，坐标均为 `(row, column)`。All coordinates are `(row, column)`.
#[pyfunction]
#[pyo3(
    name = "get_all_not_and_is_mine_on_board",
    signature = (game_board)
)]
fn py_get_all_not_and_is_mine_on_board(
    mut game_board: Vec<Vec<i32>>,
) -> PyResult<(Vec<Vec<i32>>, Vec<(usize, usize)>, Vec<(usize, usize)>)> {
    let (mut a_mats, mut xs, mut bs, _, _) = refresh_matrixs(&game_board);
    let (not, is) =
        get_all_not_and_is_mine_on_board(&mut a_mats, &mut xs, &mut bs, &mut game_board);
    Ok((game_board, not, is))
}

/// 单集合判雷引擎（低级接口）。输入分段矩阵和游戏局面，会就地修改矩阵与局面，把确定的是雷/非雷标为 11/12。
///
/// Direct (single-set) deduction engine (low-level). It mutates the segmented matrices and game board, marking determined mines/safe cells as 11/12.
///
/// # 参数 / Parameters
/// - `a_mats`, `xs`, `bs`: 由 `refresh_matrixs` 得到的分段矩阵、变量坐标和常数。Segmented matrices, variable coordinates, and constants from `refresh_matrixs`.
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(a_mats, xs, bs, board_of_game, not_mine, is_mine)`。The updated inputs plus safe/mine coordinate lists.
///
/// # 异常 / Raises
/// `PyRuntimeError`: 局面矛盾时，例如数字 2 周围只有 1 个未打开格（Rust 错误码 6）。When the board is contradictory, e.g. a 2 with only one unopened neighbor (Rust code 6).
#[pyfunction]
#[pyo3(name = "solve_direct")]
fn py_solve_direct(
    mut a_mats: Vec<Vec<Vec<i32>>>,
    mut xs: Vec<Vec<(usize, usize)>>,
    mut bs: Vec<Vec<i32>>,
    mut board_of_game: Vec<Vec<i32>>,
) -> PyResult<(
    Vec<Vec<Vec<i32>>>,
    Vec<Vec<(usize, usize)>>,
    Vec<Vec<i32>>,
    Vec<Vec<i32>>,
    Vec<(usize, usize)>,
    Vec<(usize, usize)>,
)> {
    let not;
    let is;
    let t = solve_direct(&mut a_mats, &mut xs, &mut bs, &mut board_of_game);
    match t {
        Ok(aa) => {
            not = aa.0;
            is = aa.1;
        }
        Err(code) => return Err(PyErr::new::<PyRuntimeError, _>(format!("code: {}.", code))),
    };
    // let (not, is) = solve_direct(&mut a_mats, &mut xs, &mut bs, &mut board_of_game);
    Ok((a_mats, xs, bs, board_of_game, not, is))
}


/// Win7 规则埋雷引擎：起手位置保证开空（0 区域），其余位置的雷均匀分布。
///
/// Win7-rule mine layer: the opening cell is guaranteed to open a zero region; the remaining mines are uniformly distributed.
///
/// # 参数 / Parameters
/// - `row`: 局面行数。Number of rows.
/// - `column`: 局面列数。Number of columns.
/// - `mine_num`: 雷数。Number of mines.
/// - `x0`: 起手位置的行。Opening row.
/// - `y0`: 起手位置的列。Opening column.
///
/// # 返回值 / Returns
/// 二维真实局面：0 为空，1–8 为数字，-1 为雷。A 2-D true board: 0 empty, 1–8 numbers, -1 mines.
#[pyfunction]
#[pyo3(
    name = "laymine_op",
    signature = (row, column, mine_num, x0, y0)
)]
fn py_laymine_op(
    row: usize,
    column: usize,
    mine_num: usize,
    x0: usize,
    y0: usize,
) -> PyResult<Vec<Vec<i32>>> {
    Ok(laymine_op(row, column, mine_num, x0, y0))
}

/// 枚举法判雷引擎：输入游戏局面，内部生成分段矩阵，返回 `(非雷坐标, 是雷坐标)`；不修改输入局面。
///
/// Enumeration deduction engine: takes a game board, builds segmented matrices internally, and returns `(safe coordinates, mine coordinates)` without modifying the input board.
///
/// # 参数 / Parameters
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
///
/// # 返回值 / Returns
/// `(not_mine, is_mine)`，坐标均为 `(row, column)`。Both lists use `(row, column)`.
///
/// # 边界 / Edge cases
/// 若某段的变量数超过内部枚举上限，可能直接返回空列表；枚举过长或无解属于未定义行为。If a segment exceeds the internal enumeration limit, empty lists may be returned; overlong or unsolvable enumeration is undefined behavior.
#[pyfunction]
#[pyo3(name = "solve_enumerate")]
fn py_solve_enumerate(
    board_of_game: Vec<Vec<i32>>,
) -> PyResult<(Vec<(usize, usize)>, Vec<(usize, usize)>)> {
    let (a_mats, xs, bs, _, _) = refresh_matrixs(&board_of_game);
    let (not, is) = solve_enumerate(&a_mats, &xs, &bs);
    Ok((not, is))
}

/// 用模板（工型、回型、器型）检测真实局面中明显的死猜结构；返回 `True` 表示检测到。
///
/// Detect obvious dead-guess patterns in a true board using template matching (I-, O-, and T-like shapes); returns `True` when a pattern is found.
///
/// # 参数 / Parameters
/// - `board_check`: 真实局面，负数表示雷；局面至少 4×4。True board with negative values for mines; at least 4×4.
///
/// # 返回值 / Returns
/// `True` 表示检测到明显死猜结构。`True` means an obvious dead-guess structure was found.
///
/// # 备注 / Notes
/// `True` 不意味着局面必然无解，`False` 也不保证无猜；真正判断请用 `is_solvable`。`True` does not prove unsolvability, and `False` does not guarantee a no-guess board; use `is_solvable` for the real test.
#[pyfunction]
#[pyo3(name = "unsolvable_structure")]
fn py_unsolvable_structure(board_check: Vec<Vec<i32>>) -> PyResult<bool> {
    Ok(unsolvable_structure(&board_check))
}

/// 从 `(x0, y0)` 开始模拟无猜扫雷，判断整个真实局面是否可无猜解决。
///
/// Simulate no-guess play starting at `(x0, y0)` and decide whether the whole true board is solvable without guessing.
///
/// # 参数 / Parameters
/// - `board`: 真实局面，行优先，负数表示雷。Row-major true board with negative values for mines.
/// - `x0`: 起手行。Opening row.
/// - `y0`: 起手列。Opening column.
///
/// # 返回值 / Returns
/// `True` 表示可无猜解决；起点是雷、含明显死猜结构或必须猜时返回 `False`。`True` if solvable without guessing; `False` if the start is a mine, an obvious dead-guess structure exists, or a guess is required.
///
/// # 备注 / Notes
/// 不考虑剩余雷数；局面应大于 6×6。Remaining mine count is ignored; the board should be larger than 6×6.
#[pyfunction]
#[pyo3(
    name = "is_solvable",
    signature = (board, x0, y0)
)]
fn py_is_solvable(board: Vec<Vec<i32>>, x0: usize, y0: usize) -> PyResult<bool> {
    Ok(is_solvable(&board, x0, y0))
}

/// 筛选法单线程无猜埋雷：重复生成 Win7 规则局面，直到 `is_solvable` 成功或达到 `max_times`。
///
/// Single-threaded filtering mine layer: repeatedly generate Win7-rule boards until `is_solvable` succeeds or `max_times` attempts are exhausted.
///
/// # 参数 / Parameters
/// - `row`, `column`: 局面行数、列数。Rows and columns.
/// - `mine_num`: 雷数。Number of mines.
/// - `x0`, `y0`: 起手位置的行、列。Opening row and column.
/// - `max_times`: 最大尝试次数，默认 1,000,000。Maximum attempts; default 1,000,000.
///
/// # 返回值 / Returns
/// `(board, success)`；`success=False` 时返回最后生成的局面，此时不保证无猜。When `success=False`, the last generated board is returned and is not guaranteed to be no-guess.
///
/// # 备注 / Notes
/// 雷在剩余格子中均匀分布；不能生成任意高雷密度。Mines are uniform over the remaining cells; arbitrary high densities are not supported.
#[pyfunction]
#[pyo3(
    name = "laymine_solvable",
    signature = (row, column, mine_num, x0, y0, max_times = 1000000)
)]
pub fn py_laymine_solvable(
    row: usize,
    column: usize,
    mine_num: usize,
    x0: usize,
    y0: usize,
    max_times: usize,
) -> PyResult<(Vec<Vec<i32>>, bool)> {
    Ok(laymine_solvable(row, column, mine_num, x0, y0, max_times))
}

/// 筛选法 8 线程无猜埋雷。返回 `(board, success)`；失败时返回最后生成的局面，不保证无猜。
///
/// Eight-threaded filtering mine layer. Returns `(board, success)`; on failure the last board is returned and is not guaranteed to be no-guess.
///
/// # 参数 / Parameters
/// - `row`, `column`: 局面行数、列数。Rows and columns.
/// - `mine_num`: 雷数。Number of mines.
/// - `x0`, `y0`: 起手位置的行、列。Opening row and column.
/// - `max_times`: 总尝试次数，默认 1,000,000；会分配给 8 个线程。Total attempts; default 1,000,000, split across 8 threads.
///
/// # 返回值 / Returns
/// `(board, success)`。The generated board and success flag.
///
/// # 备注 / Notes
/// 尝试计数不精确；高级局面雷数约 130 以上可能无法生成。Attempt counts are approximate; Expert boards with roughly 130+ mines may fail.
#[pyfunction]
#[pyo3(
    name = "laymine_solvable_thread",
    signature = (row, column, mine_num, x0, y0, max_times = 1000000)
)]
pub fn py_laymine_solvable_thread(
    row: usize,
    column: usize,
    mine_num: usize,
    x0: usize,
    y0: usize,
    max_times: usize,
) -> PyResult<(Vec<Vec<i32>>, bool)> {
    Ok(laymine_solvable_thread(
        row, column, mine_num, x0, y0, max_times,
    ))
}

/// 调整法无猜埋雷：可以生成任意雷密度的局面，但雷不服从均匀分布。
///
/// Adjustment-based no-guess mine layer: supports arbitrary mine densities, but mines are not uniformly distributed.
///
/// # 参数 / Parameters
/// - `row`, `column`: 局面行数、列数。Rows and columns.
/// - `mine_num`: 雷数。Number of mines.
/// - `x0`, `y0`: 起手位置的行、列。Opening row and column.
///
/// # 返回值 / Returns
/// `(board, success)`。The generated board and success flag.
///
/// # 边界 / Edge cases
/// 高级局面 120–300 雷时约 1/10 概率出现死猜；若雷数多到起手无法开空，返回普通 `laymine` 局面，且仅在只剩一个安全格时 `success=True`。For Expert boards with 120–300 mines, dead guesses occur about 1/10 of the time. If there are too many mines to open an area, a plain `laymine` board is returned and `success=True` only when exactly one safe cell remains.
#[pyfunction]
#[pyo3(
    name = "laymine_solvable_adjust",
    signature = (row, column, mine_num, x0, y0)
)]
pub fn py_laymine_solvable_adjust(
    row: usize,
    column: usize,
    mine_num: usize,
    x0: usize,
    y0: usize,
) -> PyResult<(Vec<Vec<i32>>, bool)> {
    Ok(laymine_solvable_adjust(row, column, mine_num, x0, y0))
}

/// 枚举法概率引擎。内部先调用 `mark_board(..., remark=True)` 自动纠正标雷，再计算概率。
///
/// Enumeration probability engine. It first calls `mark_board(..., remark=True)` to clear and re-mark flags, then computes probabilities.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先；可用 11/12 预标记。Row-major game board; 11/12 pre-marks are allowed.
/// - `mine_num`: 大于等于 1 时表示总雷数；小于 1 时表示雷密度（总格数 × 比例）。At least 1 means total mines; below 1 means density (cell count × ratio).
///
/// # 返回值 / Returns
/// `(edge_probabilities, interior_probability, [min, current, max], enum_length)`：
/// - `edge_probabilities`：边缘格概率列表 `[((row, column), p)]`，`p` 为 0–1；
/// - `interior_probability`：内部未知格的概率，没有内部区域时为 `NaN`；
/// - `[min, current, max]`：未知雷数范围（总雷数减去已标雷）；
/// - `enum_length`：本次计算所需的最大枚举长度。
///
/// The tuple contains edge probabilities, the interior probability (`NaN` when there is no interior region), the unknown-mine range, and the required enumeration length.
///
/// # 异常 / Raises
/// `PyRuntimeError`: 标记阶段无解、枚举阶段无解或未知错误。When marking or enumeration finds an inconsistent board, or another error occurs.
#[pyfunction]
#[pyo3(
    name = "cal_probability_enum",
    signature = (game_board, mine_num)
)]
fn py_cal_probability_enum(
    mut game_board: Vec<Vec<i32>>,
    mine_num: f64,
) -> PyResult<(Vec<((usize, usize), f64)>, f64, [usize; 3], usize)> {
    // mine_num为局面中雷的总数，不管有没有标
    // 还返回局面中雷数的范围
    mark_board(&mut game_board, true)
        .map_err(|_| PyErr::new::<PyRuntimeError, _>("标记阶段无解的局面"))?;
    match cal_probability_enum(&game_board, mine_num) {
        Ok(t) => return Ok(t),
        Err(1) => return Err(PyErr::new::<PyRuntimeError, _>("枚举阶段无解的局面")),
        _ => return Err(PyErr::new::<PyRuntimeError, _>("未知的错误")),
    };
}


/// JSMinesweeper 概率引擎移植版。返回结构与 `cal_probability_enum` 相同，同样会先自动纠正标雷。
///
/// Port of the JSMinesweeper probability engine. The return structure is the same as `cal_probability_enum`, and flags are re-marked automatically.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先。Row-major game board.
/// - `mine_num`: 大于等于 1 为总雷数，小于 1 为雷密度。At least 1 means total mines; below 1 means density.
///
/// # 返回值 / Returns
/// `(edge_probabilities, interior_probability, [min, current, max], complexity)`：前三个字段与 `cal_probability_enum` 相同，但 `[min, current, max]` 是**包含已标雷**的总雷数范围；最后一项是反映求解复杂度的指标（通常为最大独立集格数）。The first three fields match `cal_probability_enum`, except `[min, current, max]` is the total mine-count range **including flags**; the last item is a complexity indicator (usually the maximum independent-set size).
///
/// # 异常 / Raises
/// `PyRuntimeError`: 标记阶段无解或枚举阶段无解。When marking or enumeration finds an inconsistent board.
#[pyfunction]
#[pyo3(
    name = "cal_probability_csp",
    signature = (game_board, mine_num)
)]
fn py_cal_probability_csp(
    mut game_board: Vec<Vec<i32>>,
    mine_num: f64,
) -> PyResult<(Vec<((usize, usize), f64)>, f64, [usize; 3], usize)> {
    // mine_num为局面中雷的总数，不管有没有标
    // 还返回局面中雷数的范围
    mark_board(&mut game_board, true)
        .map_err(|_| PyErr::new::<PyRuntimeError, _>("标记阶段无解的局面"))?;
    match cal_probability_csp(&game_board, mine_num) {
        Ok(t) => return Ok(t),
        Err(1) => return Err(PyErr::new::<PyRuntimeError, _>("枚举阶段无解的局面")),
        _ => return Err(PyErr::new::<PyRuntimeError, _>("未知的错误")),
    };
}


/// 计算局面中各位置是雷的概率，按照所在的位置返回。内部会先自动纠正错误的标雷。
///
/// Compute per-cell mine probabilities in board layout. Incorrect flags are re-marked automatically first.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先。Row-major game board.
/// - `mine_num`: 大于等于 1 时表示总雷数；小于 1 时表示雷密度。At least 1 means total mines; below 1 means density.
///
/// # 返回值 / Returns
/// `(probabilities, [min, current, max])`：
/// - `probabilities`：与局面同形状的二维概率，已标雷为 1.0，已确定安全/已打开为 0.0，未知内部格使用统一概率；
/// - `[min, current, max]`：未知雷数范围（总雷数减去已标雷）。
///
/// A board-shaped probability matrix (flags 1.0, known safe/opened 0.0, unknown interior cells share one probability) and the unknown-mine range.
///
/// # 异常 / Raises
/// `PyRuntimeError`: 标记阶段无解或枚举阶段无解。When marking or enumeration finds an inconsistent board.
#[pyfunction]
#[pyo3(
    name = "cal_probability_onboard",
    signature = (game_board, mine_num)
)]
fn py_cal_probability_onboard(
    // 可以接受无解的局面
    mut game_board: Vec<Vec<i32>>,
    mine_num: f64,
) -> PyResult<(Vec<Vec<f64>>, [usize; 3])> {
    // mine_num为局面中雷的总数，不管有没有标
    let legal_flag = mark_board(&mut game_board, true);
    match legal_flag {
        Ok(_) => {}
        Err(_) => return Err(PyErr::new::<PyRuntimeError, _>("标记阶段无解的局面")),
    }
    match cal_probability_onboard(&game_board, mine_num) {
        Ok(t) => return Ok(t),
        Err(_) => return Err(PyErr::new::<PyRuntimeError, _>("枚举阶段无解的局面")),
    };
}

/// 在标准高级局面（16×30、99 雷）上采样 `n` 个局面，统计 3BV 的直方图。
///
/// Sample `n` standard Expert boards (16×30, 99 mines) and return a 3BV histogram.
///
/// # 参数 / Parameters
/// - `x0`, `y0`: 起手位置的行、列。Opening row and column.
/// - `n`: 采样局数（会分配给 16 个线程）。Number of sampled boards, split across 16 threads.
///
/// # 返回值 / Returns
/// 长度 382 的列表，下标为 3BV，值为该 3BV 出现的次数。A 382-element list where index is 3BV and value is its frequency.
#[pyfunction]
#[pyo3(
    name = "sample_bbbvs_exp",
    signature = (x0, y0, n)
)]
fn py_sample_bbbvs_exp(x0: usize, y0: usize, n: usize) -> PyResult<[usize; 382]> {
    Ok(sample_bbbvs_exp(x0, y0, n))
}

// #[pyfunction]
// #[pyo3(name = "OBR_board", signature = (data_vec, height, width))]
// fn py_obr_board_old(data_vec: Vec<usize>, height: usize, width: usize) -> PyResult<Vec<Vec<i32>>> {
//     let _ = Python::with_gil(|py| {
//         let deprecation_warning = py.get_type_bound::<pyo3::exceptions::PyDeprecationWarning>();
//         PyErr::warn_bound(py, &deprecation_warning, "Renamed to obr_board", 0)?;
//         Ok::<(), PyErr>(())
//     });
//     // Ok(obr_board(data_vec, height, width).unwrap())
//     match obr_board(data_vec, height, width) {
//         //判断方法结果
//         Ok(ans) => Ok(ans),
//         Err(_e) => Ok(vec![vec![200]]),
//     }
// }


/// 光学局面识别（OBR）：从截图像素识别真实局面。
///
/// Optical board recognition (OBR): recognize a true board from screenshot pixels.
///
/// # 参数 / Parameters
/// - `data_vec`: 行优先的 RGBA 像素，每个像素 4 个 0–255 整数，长度为 `height * width * 4`。Row-major RGBA pixels, four 0–255 integers per pixel; length is `height * width * 4`.
/// - `height`: 图像高度（像素），必须大于 24。Image height in pixels; must be greater than 24.
/// - `width`: 图像宽度（像素），必须大于 24。Image width in pixels; must be greater than 24.
///
/// # 返回值 / Returns
/// 识别出的真实局面；标雷、红雷和叉雷统一识别为 10。The recognized true board; flags, red mines, and wrong flags are all returned as 10.
///
/// # 边界 / Edge cases
/// 需要当前工作目录存在 `params.onnx`；识别可能失败，Python 包装此时返回 `[[200]]` 作为哨兵，而不是抛出异常。Requires `params.onnx` in the current working directory. Recognition may fail; the Python wrapper then returns `[[200]]` as a sentinel instead of raising.
#[pyfunction]
#[pyo3(name = "obr_board", signature = (data_vec, height, width))]
fn py_obr_board(data_vec: Vec<usize>, height: usize, width: usize) -> PyResult<Vec<Vec<i32>>> {
    // Ok(obr_board(data_vec, height, width).unwrap())
    match obr_board(data_vec, height, width) {
        //判断方法结果
        Ok(ans) => Ok(ans),
        Err(_e) => Ok(vec![vec![200]]),
    }
}

/// 用单集合、双集合判雷预处理游戏局面，就地标出确定的雷（11）和非雷（12），返回更新后的局面。
///
/// Preprocess a game board with direct and two-set deduction, mark determined mines (11) and safe cells (12) in place, and return the updated board.
///
/// # 参数 / Parameters
/// - `game_board`: 游戏局面，行优先。Row-major game board.
/// - `remark`: 为 `True` 时先把已有的 11/12 重置为 10；为 `False` 时保留现有标记并继续推导。When `True`, existing 11/12 marks are reset to 10 first; when `False`, existing marks are kept.
///
/// # 返回值 / Returns
/// 更新后的游戏局面。The updated game board.
///
/// # 异常 / Raises
/// 局面标错或无解时可能抛出异常。May raise when the board has incorrect flags or is inconsistent.
#[pyfunction]
#[pyo3(
    name = "mark_board",
    signature = (game_board, remark = false)
)]
fn py_mark_board(mut game_board: Vec<Vec<i32>>, remark: bool) -> PyResult<Vec<Vec<i32>>> {
    mark_board(&mut game_board, remark).unwrap();
    Ok(game_board)
}

/// 判断在 `(row, column)` 处的操作是否为不必要的猜雷（弱无猜/准无猜规则）。会先把所有大于 10 的标记当成 10。
///
/// Decide whether the action at `(row, column)` is an unnecessary guess (weak/quasi no-guess rule). All marks greater than 10 are treated as 10 first.
///
/// # 参数 / Parameters
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
/// - `xy`: 坐标 `(row, column)`。Coordinate `(row, column)`.
///
/// # 返回值 / Returns
/// - `1`: 正确的判雷。Correct deduction.
/// - `2`: 必要的猜雷。Necessary guess.
/// - `3`: 不必要的猜雷。Unnecessary guess.
/// - `4`: 踩到必然的雷。Clicking a certain mine.
/// - `5`: 无结果，该格已经被打开。No result; the cell is already opened.
#[pyfunction]
#[pyo3(name = "is_guess_while_needless")]
fn py_is_guess_while_needless(
    mut board_of_game: Vec<Vec<i32>>,
    xy: (usize, usize),
) -> PyResult<i32> {
    Ok(is_guess_while_needless(&mut board_of_game, &xy))
}

/// 判断 `(row, column)` 处的格子能否被单集合、双集合或枚举判雷确定为雷或非雷（强无猜规则）。会先把所有大于 10 的标记当成 10。
///
/// Decide whether the cell at `(row, column)` can be determined as a mine or safe cell by direct, two-set, or enumeration deduction (strong no-guess rule). All marks greater than 10 are treated as 10 first.
///
/// # 参数 / Parameters
/// - `board_of_game`: 游戏局面，行优先。Row-major game board.
/// - `xy`: 坐标 `(row, column)`。Coordinate `(row, column)`.
///
/// # 返回值 / Returns
/// `True` 表示该格可被逻辑判定；`False` 表示不能。`True` if the cell is logically determined, otherwise `False`.
#[pyfunction]
#[pyo3(name = "is_able_to_solve")]
fn py_is_able_to_solve(mut board_of_game: Vec<Vec<i32>>, xy: (usize, usize)) -> PyResult<bool> {
    Ok(is_able_to_solve(&mut board_of_game, &xy))
}

/// 枚举 0-1 线性方程组 `A·x = b` 的全部解。
///
/// Enumerate all 0-1 solutions of the linear system `A·x = b`.
///
/// # 参数 / Parameters
/// - `a`: 系数矩阵，每行一个方程。Coefficient matrix, one equation per row.
/// - `b`: 常数向量。Constant vector.
///
/// # 返回值 / Returns
/// 解列表；每个解是长度等于矩阵列数的 0/1 列表。无解时返回空列表。A list of solutions, each a 0/1 list with one entry per column; empty if there is no solution.
#[pyfunction]
#[pyo3(name = "cal_all_solution")]
fn py_cal_all_solution(a: Vec<Vec<i32>>, b: Vec<i32>) -> PyResult<Vec<Vec<u8>>> {
    Ok(cal_all_solution(&a, &b))
}

/// 根据雷的位置计算数字。输入局面应只含 0（空）和 -1（雷），返回填好 1–8 数字的局面。
///
/// Compute numbers from mine positions. The input should contain only 0 (empty) and -1 (mine); returns a board filled with numbers 1–8.
///
/// # 参数 / Parameters
/// - `board`: 只含 0 和 -1 的局面，行优先。Row-major board containing only 0 and -1.
///
/// # 返回值 / Returns
/// 计算好数字的新局面。A new board with numbers filled in.
///
/// # 注意 / Notes
/// 不具备幂等性：重复调用会把已有数字继续累加。Not idempotent: calling again adds to existing numbers.
#[pyfunction]
#[pyo3(name = "cal_board_numbers")]
fn py_cal_board_numbers(mut board: Vec<Vec<i32>>) -> PyResult<Vec<Vec<i32>>> {
    cal_board_numbers(&mut board);
    Ok(board)
}

/// 返回指定扫雷软件版本的合法录像时间范围，单位为秒（Unix 时间戳字符串）。
///
/// Return the valid replay time range for a minesweeper software version, in seconds (Unix timestamp strings).
///
/// # 参数 / Parameters
/// - `software`: 精确的软件版本名，例如 `"Arbiter 0.52.3"`、`"Viennasweeper"`、`"元3.3.4"`。Exact software version name, e.g. `"Arbiter 0.52.3"`, `"Viennasweeper"`, or `"元3.3.4"`.
///
/// # 返回值 / Returns
/// `(start, end)`：开始、结束的 Unix 时间戳字符串（秒）。`start="0"` 表示起点未知/不限制；`end="4102415999"` 表示长期有效。Start/end Unix timestamps as strings (seconds); `"0"` means unknown/unbounded start and `"4102415999"` means long-lived.
///
/// # 异常 / Raises
/// `PyRuntimeError`: 未知软件名。When the software name is unknown.
#[pyfunction]
#[pyo3(name = "valid_time_period")]
fn py_valid_time_period(software: &str) -> PyResult<(String, String)> {
    match valid_time_period(software) {
        Ok(a) => Ok(a),
        Err(e) => Err(PyErr::new::<PyRuntimeError, _>(e)),
    }
}

// #[pyproto]
// impl PyObjectProtocol for Minesweeperboard {
//     fn __getattr__(&self, name: &str) -> PyResult<usize> {
//         match name {
//             "left" => return Ok(self.left),
//             "right" => return Ok(self.right),
//             "chording" => return Ok(self.chording),
//             "solved3BV" => return Ok(self.solved3BV),
//             "ces" => return Ok(self.ces),
//             "flag" => return Ok(self.flag),
//             _ => return Ok(999),
//         }
//     }
// }

#[pymodule]
fn ms_toollib(m: &Bound<'_, PyModule>) -> PyResult<()> {
    std::panic::set_hook(Box::new(|info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic".to_string()
        };
        let location = info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_default();
        let full = format!(
            "Rust panic at {}\nmessage: {}\n\nstack trace omitted (run with RUST_BACKTRACE=1 for backtrace)\n",
            location, msg,
        );
        let _ = std::fs::write("crash.log", &full);
    }));
    m.add_function(wrap_pyfunction!(py_refresh_matrix, m)?)?;
    m.add_function(wrap_pyfunction!(py_refresh_matrixs, m)?)?;
    m.add_function(wrap_pyfunction!(py_refresh_matrixses, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_op, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_bbbv, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_optimal_clicks, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_zini, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_hzini, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_rzini, m)?)?;
    m.add_function(wrap_pyfunction!(py_refresh_board, m)?)?;
    m.add_function(wrap_pyfunction!(py_laymine, m)?)?;
    m.add_function(wrap_pyfunction!(py_get_all_not_and_is_mine_on_board, m)?)?;
    m.add_function(wrap_pyfunction!(py_laymine_op, m)?)?;
    m.add_function(wrap_pyfunction!(py_solve_direct, m)?)?;
    m.add_function(wrap_pyfunction!(py_solve_minus, m)?)?;
    m.add_function(wrap_pyfunction!(py_solve_enumerate, m)?)?;
    m.add_function(wrap_pyfunction!(py_unsolvable_structure, m)?)?;
    m.add_function(wrap_pyfunction!(py_is_solvable, m)?)?;
    m.add_function(wrap_pyfunction!(py_laymine_solvable, m)?)?;
    m.add_function(wrap_pyfunction!(py_laymine_solvable_thread, m)?)?;
    m.add_function(wrap_pyfunction!(py_laymine_solvable_adjust, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_probability_enum, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_probability_csp, m)?)?;
    m.add_function(wrap_pyfunction!(py_sample_bbbvs_exp, m)?)?;
    m.add_function(wrap_pyfunction!(py_obr_board, m)?)?;
    // m.add_function(wrap_pyfunction!(py_obr_board_old, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_probability_onboard, m)?)?;
    m.add_function(wrap_pyfunction!(py_mark_board, m)?)?;
    m.add_function(wrap_pyfunction!(py_is_guess_while_needless, m)?)?;
    m.add_function(wrap_pyfunction!(py_is_able_to_solve, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_all_solution, m)?)?;
    m.add_function(wrap_pyfunction!(py_cal_board_numbers, m)?)?;
    m.add_function(wrap_pyfunction!(py_valid_time_period, m)?)?;
    m.add_class::<PyMinesweeperBoard>()?;
    m.add_class::<PySafeMinesweeperBoard>()?;
    m.add_class::<AvfVideo>()?;
    m.add_class::<RmvVideo>()?;
    m.add_class::<MvfVideo>()?;
    m.add_class::<EvfVideo>()?;
    m.add_class::<PyBaseVideo>()?;
    m.add_class::<PyLivePluckSnapshot>()?;
    m.add_class::<PyGameBoard>()?;
    m.add_class::<PyBoard>()?;
    m.add_class::<PySafeBoard>()?;
    m.add_class::<PySafeBoardRow>()?;
    m.add_class::<PyVideoActionStateRecorder>()?;
    m.add_class::<PyValidityReport>()?;
    m.add_class::<PyKeyDynamicParams>()?;
    m.add_class::<PyEvfs>()?;
    m.add_class::<PyEvfsCell>()?;
    Ok(())
}

// cp .\target\release\ms_toollib.dll ..\..\Solvable-Minesweeper\src\ms_toollib.pyd
// cp .\target\release\ms_toollib.dll ..\demos\python\ms_toollib.pyd
