// 定向测试：局面状态机内置的 EVF 模式（6 / 7 / 8 / 9 / 10 / 11–16）
use ms_toollib::{
    is_legacy_outside_press_version, GameBoardState, MinesweeperBoard, MouseState,
};

/// 4x4，雷在 (0,1)、(2,2)。
/// 从 (0,3) 开始扫开一片区域后，局面仍有歧义（不可解）。
fn guess_board() -> Vec<Vec<i32>> {
    vec![
        vec![1, -1, 1, 0],
        vec![1, 2, 2, 1],
        vec![0, 1, -1, 1],
        vec![0, 1, 1, 1],
    ]
}

/// 上一局面在 (0,3) 首次点击后的局面
fn guess_game_board() -> Vec<Vec<i32>> {
    vec![
        vec![10, 10, 1, 0],
        vec![10, 10, 2, 1],
        vec![10, 10, 10, 10],
        vec![10, 10, 10, 10],
    ]
}

/// 4x4，雷在 (1,0)、(1,3)、(2,3)，用于递归双击的链式场景
fn chain_board() -> Vec<Vec<i32>> {
    vec![
        vec![1, 1, 1, 1],
        vec![-1, 1, 2, -1],
        vec![1, 1, 2, -1],
        vec![0, 0, 1, 1],
    ]
}

fn board_of(mode: u16, board: Vec<Vec<i32>>, game_board: Vec<Vec<i32>>) -> MinesweeperBoard<Vec<Vec<i32>>> {
    let mut b = MinesweeperBoard::<Vec<Vec<i32>>>::new(board);
    b.set_mode(mode);
    b.game_board = game_board;
    b.game_board_state = GameBoardState::Playing;
    b
}

fn mine_count(board: &Vec<Vec<i32>>) -> usize {
    board
        .iter()
        .map(|row| row.iter().filter(|&&v| v == -1).count())
        .sum()
}

fn click(b: &mut MinesweeperBoard<Vec<Vec<i32>>>, pos: (usize, usize)) {
    b.step("lc", pos).unwrap();
    b.step("lr", pos).unwrap();
}

#[test]
fn mode_6_first_click_is_exempt() {
    let mut b = MinesweeperBoard::<Vec<Vec<i32>>>::new(guess_board());
    b.set_mode(6);
    click(&mut b, (0, 3));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_eq!(b.game_board[0][3], 0);
}

#[test]
fn mode_6_relayout_to_mine_loses() {
    let mut b = board_of(6, guess_board(), guess_game_board());
    click(&mut b, (1, 1));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert_eq!(b.board[1][1], -1);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_6_determined_safe_opens_normally() {
    let mut b = board_of(6, guess_board(), guess_game_board());
    // (2,1) 已被判雷引擎确定为非雷，无法重排成雷
    click(&mut b, (2, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_eq!(b.game_board[2][1], 1);
    assert!(!b.board_changed);
}

#[test]
fn mode_9_relayout_keeps_solvable_and_no_loss() {
    let mut b = board_of(9, guess_board(), guess_game_board());
    click(&mut b, (2, 2));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_ne!(b.board[2][2], -1);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_9_determined_mine_loses() {
    // 除雷以外的格子全部打开，只剩下两个雷未打开，任何一致的雷局都不能让 (2,2) 变成非雷
    let board = guess_board();
    let mut gb = vec![vec![10; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            if board[i][j] != -1 {
                gb[i][j] = board[i][j];
            }
        }
    }
    let mut b = board_of(9, board, gb);
    click(&mut b, (2, 2));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(!b.board_changed);
}

#[test]
fn mode_10_relayout_without_solvable_requirement() {
    let mut b = board_of(10, guess_board(), guess_game_board());
    click(&mut b, (2, 2));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_ne!(b.board[2][2], -1);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_10_determined_mine_loses() {
    let board = guess_board();
    let mut gb = vec![vec![10; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            if board[i][j] != -1 {
                gb[i][j] = board[i][j];
            }
        }
    }
    let mut b = board_of(10, board, gb);
    click(&mut b, (2, 2));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
}

/// 链式双击的局面：(1,1)=1 已打开，三个雷已标出
fn chain_game_board() -> Vec<Vec<i32>> {
    vec![
        vec![10, 10, 10, 10],
        vec![11, 1, 10, 11],
        vec![10, 10, 10, 11],
        vec![10, 10, 10, 10],
    ]
}

fn chord_at(b: &mut MinesweeperBoard<Vec<Vec<i32>>>, pos: (usize, usize)) {
    b.step("cc", pos).unwrap();
    b.step("lr", pos).unwrap();
}

#[test]
fn mode_11_chord_recursion() {
    let mut b = board_of(11, chain_board(), chain_game_board());
    chord_at(&mut b, (1, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    // (0,3) 不与 (1,1) 相邻，只能由连锁静默双击打开
    assert!(b.game_board[0][3] < 10);
    // 玩家只做了一次双击；连锁的自动双击不计数
    assert_eq!(b.double, 1);
    assert_eq!(b.dce, 1);
}

#[test]
fn mode_11_without_mode_does_not_recurse() {
    let mut b = board_of(0, chain_board(), chain_game_board());
    chord_at(&mut b, (1, 1));
    assert_eq!(b.game_board_state, GameBoardState::Playing);
    assert_eq!(b.game_board[0][3], 10);
}

/// 标雷连锁的局面：(1,1)=1 已打开，其余未打开
fn flag_game_board() -> Vec<Vec<i32>> {
    let mut gb = vec![vec![10; 4]; 4];
    gb[1][1] = 1;
    gb
}

fn flag_at(b: &mut MinesweeperBoard<Vec<Vec<i32>>>, pos: (usize, usize)) {
    b.step("rc", pos).unwrap();
    b.step("rr", pos).unwrap();
}

#[test]
fn mode_12_flag_recursion() {
    // 2×2 局面：[[ -1, -1 ], [ 2, 2 ]]
    // game_board 打开 (1,0)=2, (1,1)=2。手动标 (0,0) 后，(1,0)=2 旗数=1，剩余=1，
    // 未开格只剩 (0,1) → 单集合推必标雷，自动标 (0,1)
    let board = vec![vec![-1, -1], vec![2, 2]];
    let mut gb = vec![vec![10; 2]; 2];
    gb[1][0] = 2;
    gb[1][1] = 2;
    let mut b = board_of(12, board, gb);
    flag_at(&mut b, (0, 0));
    assert_eq!(b.game_board[0][1], 11); // 自动标雷
    assert_eq!(b.flag, 2);               // 手动 1 + 自动 1
    assert_eq!(b.double, 0);             // mode 12 只自动标雷，不自动双击
}

#[test]
fn mode_12_flag_recursion_chain() {
    // 链式自动标雷：手动标一个 → 触发两个 → 再触发一个
    // 3×3 局面：
    //   [[ -1, 2, -1 ],
    //    [  2, 3,  2 ],
    //    [ -1, 2, -1 ]]
    // 雷 (0,0) (0,2) (2,0) (2,2)
    let board = vec![
        vec![-1, 2, -1],
        vec![2, 3, 2],
        vec![-1, 2, -1],
    ];
    let mut gb = vec![vec![10; 3]; 3];
    gb[0][1] = 2;
    gb[1][0] = 2;
    gb[1][1] = 3;
    gb[1][2] = 2;
    gb[2][1] = 2;
    let mut b = board_of(12, board, gb);
    flag_at(&mut b, (0, 0));
    // 第 1 轮：(0,1)=2 → (0,2)；(1,0)=2 → (2,0)
    assert_eq!(b.game_board[0][2], 11);
    assert_eq!(b.game_board[2][0], 11);
    // 第 2 轮：(2,1)=2 → (2,2)
    assert_eq!(b.game_board[2][2], 11);
    assert_eq!(b.flag, 4);
}

#[test]
fn mode_13_both_recursions() {
    // 13 = 双击标雷递归：交替跑标雷↔双击
    // 先手动双击触发全局双击连锁
    let mut chorded = board_of(13, chain_board(), chain_game_board());
    chord_at(&mut chorded, (1, 1));
    assert!(chorded.game_board[0][3] < 10);
    assert_eq!(chorded.double, 1);
    assert_eq!(chorded.dce, 1);

    // 链式自动标雷 + 自动双击的组合局面：手动标一个 → 自动标一堆 → 自动双击一堆
    // 3×3 局面：
    //   [[ -1, 2, -1 ],
    //    [  2, 3,  2 ],
    //    [ -1, 2, -1 ]]
    let board = vec![
        vec![-1, 2, -1],
        vec![2, 3, 2],
        vec![-1, 2, -1],
    ];
    let mut gb = vec![vec![10; 3]; 3];
    gb[0][1] = 2;
    gb[1][0] = 2;
    gb[1][1] = 3;
    gb[1][2] = 2;
    gb[2][1] = 2;
    let mut flagged = board_of(13, board, gb);
    flag_at(&mut flagged, (0, 0));
    // run_flag_recursive → 自动标 (0,2), (2,0), (2,2)
    assert_eq!(flagged.game_board[0][2], 11);
    assert_eq!(flagged.game_board[2][0], 11);
    assert_eq!(flagged.game_board[2][2], 11);
    // 所有 4 个雷都被标完，局面应该能自动判胜（全标雷 + 全打开）
    assert!(
        flagged.game_board_state == GameBoardState::Win
            || matches!(flagged.game_board_state, GameBoardState::Playing)
    );
    assert_eq!(flagged.double, 0); // 全部自动完成，玩家没手动双击
}

// ---- 14/15/16：无猜 X 递归。开局埋雷是 Python 侧负责（laymine_solvable），
//      状态机只负责游戏进行期的递归连锁，行为与 11/12/13 完全一致。
//      左键踩雷直接判负——这里用 guess_board（有歧义的局面）验证状态机不做可猜重排。

#[test]
fn mode_14_click_on_mine_loses() {
    // 无猜双击递归：左键踩雷直接判负（状态机不做可猜重排）
    let mut b = board_of(14, guess_board(), guess_game_board());
    click(&mut b, (2, 2)); // (2,2) 是雷
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(!b.board_changed);
}

#[test]
fn mode_14_chord_recursion() {
    // 双击递归仍然有效：手动双击后自动扫全局执行
    let mut b = board_of(14, chain_board(), chain_game_board());
    chord_at(&mut b, (1, 1));
    assert!(b.game_board[0][3] < 10);
    assert_eq!(b.double, 1);
    assert_eq!(b.dce, 1);
}

#[test]
fn mode_15_click_on_mine_loses() {
    let mut b = board_of(15, guess_board(), guess_game_board());
    click(&mut b, (2, 2));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
}

#[test]
fn mode_15_flag_recursion() {
    let board = vec![vec![-1, -1], vec![2, 2]];
    let mut gb = vec![vec![10; 2]; 2];
    gb[1][0] = 2;
    gb[1][1] = 2;
    let mut b = board_of(15, board, gb);
    flag_at(&mut b, (0, 0));
    assert_eq!(b.game_board[0][1], 11);
    assert_eq!(b.flag, 2);
}

#[test]
fn mode_16_both_recursions() {
    // 双击 + 标雷两种触发都有效
    let mut chorded = board_of(16, chain_board(), chain_game_board());
    chord_at(&mut chorded, (1, 1));
    assert!(chorded.game_board[0][3] < 10);

    let board = vec![vec![-1, -1], vec![2, 2]];
    let mut gb = vec![vec![10; 2]; 2];
    gb[1][0] = 2;
    gb[1][1] = 2;
    let mut flagged = board_of(16, board, gb);
    flag_at(&mut flagged, (0, 0));
    assert_eq!(flagged.game_board[0][1], 11);
    assert_eq!(flagged.flag, 2);
}

/// 除 (2,1) 以外的非雷格全部打开：(2,1) 由引擎判定为一定不是雷，局面可解
fn solved_except_game_board() -> Vec<Vec<i32>> {
    let board = guess_board();
    let mut gb = vec![vec![10; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            if board[i][j] != -1 {
                gb[i][j] = board[i][j];
            }
        }
    }
    gb[2][1] = 10;
    gb
}

/// 3x5，雷在 (2,1)、(2,3)，只打开 (1,1)=1、(1,2)=2。
/// 两个约束互不包含，推不出任何必然非雷格，属于只能猜的局面。
fn must_guess_board() -> Vec<Vec<i32>> {
    vec![
        vec![0, 0, 0, 0, 0],
        vec![1, 1, 2, 1, 1],
        vec![1, -1, 2, -1, 1],
    ]
}

fn must_guess_game_board() -> Vec<Vec<i32>> {
    vec![
        vec![10, 10, 10, 10, 10],
        vec![10, 1, 2, 10, 10],
        vec![10, 10, 10, 10, 10],
    ]
}

#[test]
fn mode_7_must_guess_click_on_mine_is_safe() {
    // 局面里一个能用逻辑证明的安全格都没有：点真雷也不判负
    let mut b = board_of(7, must_guess_board(), must_guess_game_board());
    click(&mut b, (2, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_ne!(b.board[2][1], -1);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_7_needless_guess_loses() {
    // 局面里还有可推出的安全格 (2,1)，玩家却点了“可能是雷”的 (1,1)。
    // 该格实际不是雷，但重排成它是雷的一致雷局后照样判负
    let mut b = board_of(7, guess_board(), guess_game_board());
    assert_eq!(b.board[1][1], 2);
    click(&mut b, (1, 1));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(b.board_changed);
    assert_eq!(b.board[1][1], -1);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_7_determined_safe_opens_normally() {
    // 该格一定不是雷：正常打开，不重排
    let mut b = board_of(7, guess_board(), solved_except_game_board());
    click(&mut b, (2, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_eq!(b.game_board[2][1], 1);
    assert!(!b.board_changed);
}

#[test]
fn mode_7_needless_guess_chord_loses() {
    // (2,2) 标了旗（真雷），双击 (1,3) 会打开实际不是雷、但“可能是雷”的 (2,3)
    let mut gb = guess_game_board();
    gb[2][2] = 11;
    let mut b = board_of(7, guess_board(), gb);
    b.flag = 1;
    chord_at(&mut b, (1, 3));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(b.board_changed);
}

#[test]
fn mode_7_must_guess_chord_does_not_lose() {
    // 只能猜的局面：双击会打开真雷 (2,1)，重排后这一击不判负
    let mut gb = must_guess_game_board();
    gb[0][2] = 11;
    let mut b = board_of(7, must_guess_board(), gb);
    b.flag = 1;
    chord_at(&mut b, (1, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert!(b.board_changed);
}

#[test]
fn mode_8_must_guess_click_on_mine_is_safe() {
    // 准无猜：推不出任何安全格、只能猜时，点到真雷豁免，重排成非雷
    let mut b = board_of(8, must_guess_board(), must_guess_game_board());
    click(&mut b, (2, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert_ne!(b.board[2][1], -1);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_8_solvable_click_on_mine_still_loses() {
    // 局面里还有可推出的安全格 (2,1)：点到真雷不豁免，直接判负
    let mut b = board_of(8, guess_board(), guess_game_board());
    click(&mut b, (2, 2));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(!b.board_changed);
}

#[test]
fn mode_8_must_guess_chord_does_not_lose() {
    // 只能猜的局面：双击会打开真雷 (2,1)，重排后这一击不判负
    let mut gb = must_guess_game_board();
    gb[0][2] = 11;
    let mut b = board_of(8, must_guess_board(), gb);
    b.flag = 1;
    chord_at(&mut b, (1, 1));
    assert_ne!(b.game_board_state, GameBoardState::Loss);
    assert!(b.board_changed);
    assert_eq!(mine_count(&b.board), 2);
}

#[test]
fn mode_8_solvable_chord_still_loses() {
    // 旗插错了位置：(1,1)、(2,3) 都不是雷，双击会把 (0,1)、(2,2) 两个雷区打开。
    // 局面还有可推出的安全格，不豁免，判负
    let mut gb = guess_game_board();
    gb[1][1] = 11;
    gb[2][3] = 11;
    let mut b = board_of(8, guess_board(), gb);
    b.flag = 2;
    chord_at(&mut b, (1, 2));
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert!(!b.board_changed);
}

#[test]
fn mode_6_sentinel_press_is_not_a_phantom_click() {
    // 按住空格看概率时，ui 把鼠标操作重定向到局面外的哨兵坐标 (row, column)。
    // 该序列：局面外按下左键 → 松开空格 → 在局面内松开左键，
    // 不应被当成一次真实点击，更不该在无猜模式下判负。
    let mut b = board_of(6, guess_board(), guess_game_board());
    b.step("lc", (4, 4)).unwrap();
    assert_eq!(b.mouse_state, MouseState::UpUp);
    b.step("lr", (1, 1)).unwrap();
    assert_eq!(b.game_board_state, GameBoardState::Playing);
    assert_eq!(b.mouse_state, MouseState::UpUp);
    assert!(!b.board_changed);
    assert_eq!(b.board[1][1], 2); // 没有发生重排
    assert_eq!(b.game_board[1][1], 10); // 没有被打开
    assert_eq!(b.left, 1); // 局面外的左键也计入次数
}

#[test]
fn legacy_outside_press_restores_phantom_click() {
    // 旧版元扫雷在局面外 4 像素边框内按下鼠标，录像里记为局面外的 `lc`。
    // 按旧规则解析时，该按下进入 DownUp，随后局面内松开应算一次真实左击。
    let mut b = board_of(6, guess_board(), guess_game_board());
    b.legacy_outside_press = true;
    b.step("lc", (4, 4)).unwrap();
    assert_eq!(b.mouse_state, MouseState::DownUp);
    b.step("lr", (1, 1)).unwrap();
    assert_eq!(b.game_board_state, GameBoardState::Loss);
    assert_eq!(b.mouse_state, MouseState::UpUp);
    assert!(b.board_changed);
    assert_eq!(b.board[1][1], -1);
    assert_eq!(b.game_board[1][1], 15);
    assert_eq!(b.left, 1);
}

#[test]
fn legacy_outside_press_version_detection() {
    assert!(is_legacy_outside_press_version("元3.1.9"));
    assert!(is_legacy_outside_press_version("元3.1.11"));
    assert!(is_legacy_outside_press_version("元3.2.0"));
    assert!(is_legacy_outside_press_version("元3.2.1"));
    assert!(!is_legacy_outside_press_version("元3.2.2"));
    assert!(!is_legacy_outside_press_version("元3.3.1"));
    assert!(!is_legacy_outside_press_version("元3.1.10"));
    assert!(!is_legacy_outside_press_version("元3.2"));
    assert!(!is_legacy_outside_press_version("Arbiter 0.52.3"));
    assert!(!is_legacy_outside_press_version(""));
}
