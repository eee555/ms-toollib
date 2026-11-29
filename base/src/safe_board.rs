#[cfg(any(feature = "py", feature = "rs"))]
use rand::{seq::SliceRandom, Rng};
// 轻量级的安全局面，防住简单的内存读取攻击。假如不读源码，攻击者需要花一些时间。

#[cfg(any(feature = "py", feature = "rs"))]
fn random_cell<R: Rng + ?Sized>(code: usize, rng: &mut R) -> [i32; 3] {
    let a = rng.gen::<i32>();
    let b = rng.gen::<i32>();
    let c = a ^ b ^ code as i32;
    [a, b, c]
}

#[cfg(any(feature = "py", feature = "rs"))]
fn decode_cell(cell: [i32; 3]) -> usize {
    (cell[0] ^ cell[1] ^ cell[2]) as usize
}

/// 安全局面的行
#[cfg(any(feature = "py", feature = "rs"))]
#[derive(Clone, Debug)]
pub struct SafeBoardRow {
    cells: Vec<[i32; 3]>,
    /// 逻辑下标到物理下标的随机置换，填充格不出现在这里。
    order: Vec<usize>,
    table: [i32; 20],
    /// 迭代器的计数器
    counter: usize,
}

/// 安全局面
#[cfg(any(feature = "py", feature = "rs"))]
#[derive(Clone, Debug)]
pub struct SafeBoard {
    value: Vec<SafeBoardRow>,
    /// 迭代器的计数器
    counter: usize,
}

#[cfg(any(feature = "py", feature = "rs"))]
impl SafeBoardRow {
    pub fn new(v: Vec<i32>) -> SafeBoardRow {
        Self::new_with_rng(v, &mut rand::thread_rng())
    }

    fn new_with_rng<R: Rng + ?Sized>(v: Vec<i32>, rng: &mut R) -> SafeBoardRow {
        let mut table: [i32; 20] = core::array::from_fn(|i| i as i32 - 3);
        table.shuffle(rng);
        let mut codes = [0usize; 20];
        for (code, &value) in table.iter().enumerate() {
            codes[(value + 3) as usize] = code;
        }

        let logical_len = v.len();
        let physical_len = logical_len + rng.gen_range(0..=8);
        let mut cells = Vec::with_capacity(physical_len);
        for _ in 0..physical_len {
            let code = rng.gen_range(0..20);
            cells.push(random_cell(code, rng));
        }
        let mut order: Vec<usize> = (0..physical_len).collect();
        order.shuffle(rng);
        order.truncate(logical_len);
        for (logical, value) in v.into_iter().enumerate() {
            let physical = order[logical];
            cells[physical] = random_cell(codes[(value + 3) as usize], rng);
        }
        SafeBoardRow {
            cells,
            order,
            table,
            counter: 0,
        }
    }

    fn logical_len(&self) -> usize {
        self.order.len()
    }

    fn code_at(&self, index: usize) -> usize {
        decode_cell(self.cells[self.order[index]])
    }

    fn value_at(&self, index: usize) -> &i32 {
        &self.table[self.code_at(index)]
    }

    pub fn into_vec(&self) -> Vec<i32> {
        (0..self.logical_len()).map(|i| *self.value_at(i)).collect()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl SafeBoard {
    pub fn new(v: Vec<Vec<i32>>) -> SafeBoard {
        let mut safe_board = vec![];
        for row in v {
            safe_board.push(SafeBoardRow::new(row));
        }
        SafeBoard {
            value: safe_board,
            counter: 0,
        }
    }
    pub fn into_vec_vec(&self) -> Vec<Vec<i32>> {
        let mut board_vec = vec![];
        for row in &self.value {
            let mut row_vec = vec![];
            for i in 0..self.get_column() {
                row_vec.push(*row.value_at(i));
            }
            board_vec.push(row_vec);
        }
        board_vec
    }
    pub fn set(&mut self, board: Vec<Vec<i32>>) {
        let mut safe_board = vec![];
        for row in board {
            safe_board.push(SafeBoardRow::new(row));
        }
        self.value = safe_board;
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl std::ops::Index<usize> for SafeBoardRow {
    type Output = i32;
    fn index(&self, index: usize) -> &Self::Output {
        self.value_at(index)
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl Iterator for SafeBoardRow {
    type Item = i32;
    fn next(&mut self) -> Option<Self::Item> {
        if self.counter < self.logical_len() {
            let value = *self.value_at(self.counter);
            self.counter += 1;
            Some(value)
        } else {
            None
        }
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl ExactSizeIterator for SafeBoardRow {
    fn len(&self) -> usize {
        self.logical_len()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl Iterator for SafeBoard {
    type Item = SafeBoardRow;
    fn next(&mut self) -> Option<Self::Item> {
        if self.counter < self.value.len() {
            let t = self.value[self.counter].clone();
            self.counter += 1;
            Some(t)
        } else {
            None
        }
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl std::ops::Index<usize> for SafeBoard {
    type Output = SafeBoardRow;
    fn index(&self, index: usize) -> &Self::Output {
        &self.value[index]
    }
}

pub trait BoardSize {
    fn get_row(&self) -> usize;
    fn get_column(&self) -> usize;
}

/// 可被整体替换的雷局，供可猜/递归模式在状态机内部重排使用。
pub trait ReplaceBoard {
    fn replace_with(&mut self, board: Vec<Vec<i32>>);
    fn to_vec_vec(&self) -> Vec<Vec<i32>>;
}

impl ReplaceBoard for Vec<Vec<i32>> {
    fn replace_with(&mut self, board: Vec<Vec<i32>>) {
        *self = board;
    }
    fn to_vec_vec(&self) -> Vec<Vec<i32>> {
        self.clone()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl ReplaceBoard for SafeBoard {
    fn replace_with(&mut self, board: Vec<Vec<i32>>) {
        self.set(board);
    }
    fn to_vec_vec(&self) -> Vec<Vec<i32>> {
        self.into_vec_vec()
    }
}

pub trait EmptyBoard: Sized {
    fn empty_board(row: usize, column: usize) -> Self;
}

impl BoardSize for Vec<Vec<i32>> {
    fn get_row(&self) -> usize {
        self.len()
    }
    fn get_column(&self) -> usize {
        self[0].len()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl From<Vec<Vec<i32>>> for SafeBoard {
    fn from(v: Vec<Vec<i32>>) -> Self {
        SafeBoard::new(v)
    }
}

impl EmptyBoard for Vec<Vec<i32>> {
    fn empty_board(row: usize, column: usize) -> Self {
        vec![vec![0; column]; row]
    }
}

impl BoardSize for &Vec<Vec<i32>> {
    fn get_row(&self) -> usize {
        self.len()
    }
    fn get_column(&self) -> usize {
        self[0].len()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl BoardSize for SafeBoard {
    fn get_row(&self) -> usize {
        self.value.len()
    }
    fn get_column(&self) -> usize {
        self.value[0].len()
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl EmptyBoard for SafeBoard {
    fn empty_board(row: usize, column: usize) -> Self {
        SafeBoard::new(vec![vec![0; column]; row])
    }
}

#[cfg(any(feature = "py", feature = "rs"))]
impl BoardSize for &SafeBoard {
    fn get_row(&self) -> usize {
        self.value.len()
    }
    fn get_column(&self) -> usize {
        self.value[0].len()
    }
}

#[cfg(all(test, any(feature = "py", feature = "rs")))]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn row_preserves_all_values_through_every_read_path() {
        let values: Vec<i32> = (-3..=16).collect();
        let row = SafeBoardRow::new_with_rng(values.clone(), &mut StdRng::seed_from_u64(7));
        assert_eq!(row.into_vec(), values);
        for (index, &value) in values.iter().enumerate() {
            assert_eq!(row[index], value);
        }
        assert_eq!(row.clone().collect::<Vec<_>>(), values);
    }

    #[test]
    fn equal_rows_have_different_physical_representations() {
        let values = vec![-1, 0, 1, 2, -1, 0, 1, 2];
        let first = SafeBoardRow::new_with_rng(values.clone(), &mut StdRng::seed_from_u64(11));
        let second = SafeBoardRow::new_with_rng(values.clone(), &mut StdRng::seed_from_u64(29));
        assert_eq!(first.into_vec(), values);
        assert_eq!(second.into_vec(), values);
        assert!(
            first.table != second.table
                || first.order != second.order
                || first.cells != second.cells
        );
    }

    #[test]
    fn permutation_and_padding_stay_outside_logical_access() {
        let values = vec![0, 1, -1, 3];
        let row = SafeBoardRow::new_with_rng(values.clone(), &mut StdRng::seed_from_u64(41));
        let mut order = row.order.clone();
        order.sort_unstable();
        assert_eq!(order.len(), values.len());
        assert!(order.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(order.iter().all(|&index| index < row.cells.len()));
        assert!(row.cells.len() >= values.len());
        assert!(row.cells.len() <= values.len() + 8);
        assert!(row.cells.iter().all(|&cell| decode_cell(cell) < 20));
        assert_eq!(row.into_vec(), values);

        let empty = SafeBoardRow::new_with_rng(Vec::new(), &mut StdRng::seed_from_u64(43));
        assert!(empty.into_vec().is_empty());
        assert!(empty.order.is_empty());
        assert!(empty.cells.len() <= 8);
    }

    #[test]
    fn clone_and_set_preserve_values_and_refresh_layout() {
        let original = vec![vec![0, 1, -1], vec![2, 3, 4]];
        let mut board = SafeBoard::new(original.clone());
        assert_eq!(board.clone().into_vec_vec(), original);

        let previous = board.value[0].cells.clone();
        board.set(original.clone());
        assert_eq!(board.into_vec_vec(), original);
        assert_ne!(previous, board.value[0].cells);

        let replacement = vec![vec![-3, 8, 16], vec![5, 6, 7]];
        board.set(replacement.clone());
        assert_eq!(board.into_vec_vec(), replacement);
    }
}
