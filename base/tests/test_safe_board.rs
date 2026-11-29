use ms_toollib::videos::base_video::NewBaseVideo2;
use ms_toollib::{BaseVideo, SafeBoard};

#[test]
fn safe_board_works() {
    let board = vec![
        vec![1, 1, 1, 1, 1, 2, 2, 2],
        vec![1, -1, 1, 2, -1, 3, -1, -1],
        vec![1, 1, 1, 3, -1, 5, 3, 3],
        vec![0, 0, 0, 2, -1, 3, -1, 1],
        vec![0, 0, 0, 1, 1, 3, 2, 2],
        vec![0, 0, 0, 0, 0, 2, -1, 2],
        vec![0, 1, 1, 1, 0, 2, -1, 2],
        vec![0, 1, -1, 1, 0, 1, 1, 1],
    ];
    let my_board = SafeBoard::new(board.clone());
    assert_eq!(my_board.into_vec_vec(), board);
}

#[test]
fn base_video_safe_board_works() {
    let board = vec![
        vec![1, 1, 1, 1, 1, 2, 2, 2],
        vec![1, -1, 1, 2, -1, 3, -1, -1],
        vec![1, 1, 1, 3, -1, 5, 3, 3],
        vec![0, 0, 0, 2, -1, 3, -1, 1],
        vec![0, 0, 0, 1, 1, 3, 2, 2],
        vec![0, 0, 0, 0, 0, 2, -1, 2],
        vec![0, 1, 1, 1, 0, 2, -1, 2],
        vec![0, 1, -1, 1, 0, 1, 1, 1],
    ];
    let mut my_board = BaseVideo::<SafeBoard>::new(board, 16);
    let board = vec![
        vec![1, 1, 1, 0, 0, 0, 1, 1],
        vec![1, -1, 1, 0, 0, 0, 2, -1],
        vec![1, 1, 2, 1, 1, 0, 2, -1],
        vec![0, 1, 2, -1, 1, 1, 2, 2],
        vec![1, 2, -1, 2, 1, 1, -1, 1],
        vec![1, -1, 3, 3, 1, 2, 1, 1],
        vec![2, 3, -1, 2, -1, 1, 0, 0],
        vec![-1, 2, 1, 2, 1, 1, 0, 0],
    ];
    let _ = my_board.set_board(board.clone());
    assert_eq!(my_board.minesweeper_board.board.into_vec_vec(), board);
    let _ = my_board.step("lc", (18, 18));
    let _ = my_board.step("lr", (18, 18));
    let final_board = my_board.minesweeper_board.board.into_vec_vec();
    assert_eq!(final_board.len(), 8);
    assert!(final_board.iter().all(|row| row.len() == 8));
}
