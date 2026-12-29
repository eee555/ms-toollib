use crate::PyGameBoard;
use ms_toollib_original::videos::base_video::{BaseVideo, NewBaseVideo2};
use ms_toollib_original::videos::types::{Event, KeyDynamicParams};
use ms_toollib_original::MouseState;
use ms_toollib_original::*;
use pyo3::{IntoPyObjectExt, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;

/// 列式导出鼠标事件。include_mv=false 对应 click_events()，true 对应 mouse_events()。
pub fn collect_mouse_events<T>(
    core: &BaseVideo<T>,
    include_mv: bool,
) -> (
    Vec<f64>,
    Vec<String>,
    Vec<u16>,
    Vec<u16>,
    Vec<u8>,
    Vec<usize>,
) {
    let mut times = Vec::new();
    let mut mouses = Vec::new();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let mut useful_levels = Vec::new();
    let mut mouse_states = Vec::new();
    for e in &core.video_action_state_recorder {
        if let Some(Event::Mouse(m)) = &e.event {
            if !include_mv && m.mouse == "mv" {
                continue;
            }
            times.push(e.time);
            mouses.push(m.mouse.clone());
            xs.push(m.x);
            ys.push(m.y);
            useful_levels.push(e.useful_level);
            mouse_states.push(mouse_state_code(&e.mouse_state));
        }
    }
    (times, mouses, xs, ys, useful_levels, mouse_states)
}

pub fn mouse_state_code(s: &MouseState) -> usize {
    match s {
        MouseState::UpUp => 1,
        MouseState::UpDown => 2,
        MouseState::UpDownNotFlag => 3,
        MouseState::DownUp => 4,
        MouseState::Chording => 5,
        MouseState::ChordingNotFlag => 6,
        MouseState::DownUpAfterChording => 7,
        MouseState::Undefined => 8,
    }
}

/// 与 click_events() 严格对齐的点击前后局面下标。
pub fn collect_click_board_mapping<T>(core: &BaseVideo<T>) -> (Vec<usize>, Vec<usize>) {
    let mut ptr_to_idx: HashMap<usize, usize> = HashMap::new();
    for (i, b) in core.game_board_stream().iter().enumerate() {
        ptr_to_idx.insert(Rc::as_ptr(b) as *const () as usize, i);
    }
    let mut prior = Vec::new();
    let mut next = Vec::new();
    for e in &core.video_action_state_recorder {
        if let Some(Event::Mouse(m)) = &e.event {
            if m.mouse == "mv" {
                continue;
            }
            let p = e
                .prior_game_board
                .as_ref()
                .and_then(|b| ptr_to_idx.get(&(Rc::as_ptr(b) as *const () as usize)).copied())
                .unwrap_or(0);
            let n = e
                .next_game_board
                .as_ref()
                .and_then(|b| ptr_to_idx.get(&(Rc::as_ptr(b) as *const () as usize)).copied())
                .unwrap_or(0);
            prior.push(p);
            next.push(n);
        }
    }
    (prior, next)
}

/// 局面流的六字段轻量投影，不缓存。
pub fn collect_game_board_stream<T>(core: &BaseVideo<T>) -> Vec<PyGameBoard> {
    core.game_board_stream()
        .iter()
        .map(|b| PyGameBoard { core: b.borrow().project() })
        .collect()
}

#[pyclass(name = "LivePluckSnapshot")]
pub struct PyLivePluckSnapshot {
    core: ms_toollib_original::videos::base_video::LivePluckSnapshot,
}

#[pymethods]
impl PyLivePluckSnapshot {
    fn poll(&self) -> PyResult<Option<f64>> {
        self.core.ready().map_err(pyo3::exceptions::PyRuntimeError::new_err)
    }

    fn wait(&self, py: Python<'_>) -> PyResult<f64> {
        py.detach(|| self.core.wait()).map_err(pyo3::exceptions::PyRuntimeError::new_err)
    }
}

#[pyclass(name = "SafeBoardRow")]
pub struct PySafeBoardRow {
    pub core: SafeBoardRow,
}

#[pymethods]
impl PySafeBoardRow {
    #[new]
    pub fn new(row: Vec<i32>) -> PySafeBoardRow {
        PySafeBoardRow {
            core: SafeBoardRow::new(row),
        }
    }
    fn __getitem__(&self, key: usize) -> PyResult<i32> {
        Ok(self.core[key])
    }
}

#[pyclass]
#[pyo3(name = "SafeBoard", subclass)]
pub struct PySafeBoard {
    pub core: SafeBoard,
}

#[pymethods]
impl PySafeBoard {
    #[new]
    pub fn new(board: Vec<Vec<i32>>) -> PySafeBoard {
        let c = SafeBoard::new(board);
        PySafeBoard { core: c }
    }
    pub fn into_vec_vec(&self) -> PyResult<Vec<Vec<i32>>> {
        Ok(self.core.into_vec_vec())
    }
    pub fn set(&mut self, board: Vec<Vec<i32>>) {
        self.core.set(board);
    }
    fn __getitem__(&self, key: isize) -> PyResult<PySafeBoardRow> {
        Ok(PySafeBoardRow::new(self.core[key as usize].into_vec()))
    }
}

#[pyclass(name = "KeyDynamicParams")]
pub struct PyKeyDynamicParams {
    pub core: KeyDynamicParams,
}

#[pymethods]
impl PyKeyDynamicParams {
    #[getter]
    fn get_left(&self) -> PyResult<usize> {
        Ok(self.core.left)
    }
    #[getter]
    fn get_right(&self) -> PyResult<usize> {
        Ok(self.core.right)
    }
    #[getter]
    fn get_double(&self) -> PyResult<usize> {
        Ok(self.core.double)
    }
    #[getter]
    fn get_lce(&self) -> PyResult<usize> {
        Ok(self.core.lce)
    }
    #[getter]
    fn get_rce(&self) -> PyResult<usize> {
        Ok(self.core.rce)
    }
    #[getter]
    fn get_dce(&self) -> PyResult<usize> {
        Ok(self.core.dce)
    }
    #[getter]
    fn get_flag(&self) -> PyResult<usize> {
        Ok(self.core.flag)
    }
    #[getter]
    fn get_bbbv_solved(&self) -> PyResult<usize> {
        Ok(self.core.get_bbbv_solved())
    }
    #[getter]
    fn get_bbbv_solved_left(&self) -> PyResult<usize> {
        Ok(self.core.bbbv_solved_left)
    }
    #[getter]
    fn get_bbbv_solved_chord(&self) -> PyResult<usize> {
        Ok(self.core.bbbv_solved_chord)
    }
    #[getter]
    fn get_op_solved(&self) -> PyResult<usize> {
        Ok(self.core.op_solved)
    }
    #[getter]
    fn get_isl_solved(&self) -> PyResult<usize> {
        Ok(self.core.isl_solved)
    }
    #[getter]
    fn get_pluck(&self) -> PyResult<f64> {
        Ok(self.core.pluck)
    }
    #[getter]
    fn get_luck(&self) -> PyResult<f64> {
        Ok(self.core.get_luck())
    }
    #[getter]
    fn get_expected_bbbv_solved_per_attempt(&self) -> PyResult<f64> {
        Ok(self.core.expected_bbbv_solved_per_attempt)
    }
    #[getter]
    fn get_expected_bbbv_solved_per_win(&self) -> PyResult<f64> {
        Ok(self.core.expected_bbbv_solved_per_win)
    }
    #[getter]
    fn get_expected_time_per_attempt(&self) -> PyResult<f64> {
        Ok(self.core.expected_time_per_attempt)
    }
    #[getter]
    fn get_expected_time_per_win(&self) -> PyResult<f64> {
        Ok(self.core.expected_time_per_win)
    }
}

#[pyclass(name = "Event", unsendable)]
#[derive(Clone)]
pub struct PyEvent {
    pub core: Event,
}

#[pymethods]
impl PyEvent {
    // ---------- 构造函数 ----------
    #[staticmethod]
    pub fn mouse(event: PyMouseEvent) -> Self {
        Self { core: Event::Mouse(event.core) }
    }

    #[staticmethod]
    pub fn game_state(event: PyGameStateEvent) -> Self {
        Self { core: Event::GameState(event.core) }
    }

    #[staticmethod]
    pub fn board(event: PyBoardEvent) -> Self {
        Self { core: Event::Board(event.core) }
    }

    #[staticmethod]
    pub fn index(event: PyIndexEvent) -> Self {
        Self { core: Event::Index(event.core) }
    }

    // ---------- 类型判断 ----------
    pub fn is_mouse(&self) -> bool {
        matches!(self.core, Event::Mouse(_))
    }

    pub fn is_game_state(&self) -> bool {
        matches!(self.core, Event::GameState(_))
    }

    pub fn is_board(&self) -> bool {
        matches!(self.core, Event::Board(_))
    }

    pub fn is_index(&self) -> bool {
        matches!(self.core, Event::Index(_))
    }

    // ---------- 解包 ----------
    pub fn unwrap_mouse(&self) -> Option<PyMouseEvent> {
        match &self.core {
            Event::Mouse(e) => Some(PyMouseEvent { core: e.clone() }),
            _ => None,
        }
    }

    pub fn unwrap_board(&self) -> Option<PyBoardEvent> {
        match &self.core {
            Event::Board(e) => Some(PyBoardEvent { core: e.clone() }),
            _ => None,
        }
    }

    pub fn unwrap_index(&self) -> Option<PyIndexEvent> {
        match &self.core {
            Event::Index(e) => Some(PyIndexEvent { core: e.clone() }),
            _ => None,
        }
    }

    pub fn unwrap_game_state(&self) -> Option<PyGameStateEvent> {
        match &self.core {
            Event::GameState(e) => Some(PyGameStateEvent { core: e.clone() }),
            _ => None,
        }
    }

    pub fn __repr__(&self) -> String {
        match &self.core {
            Event::Mouse(_) => "Event.Mouse".to_string(),
            Event::GameState(_) => "Event.GameState".to_string(),
            Event::Board(_) => "Event.Board".to_string(),
            Event::Index(_) => "Event.Index".to_string(),
        }
    }
}


#[pyclass(name = "MouseEvent", unsendable)]
#[derive(Clone)]
pub struct PyMouseEvent {
    pub core: MouseEvent,
}

#[pymethods]
impl PyMouseEvent {
    #[new]
    pub fn new(mouse: String, x: u16, y: u16) -> Self {
        Self { core: MouseEvent { mouse, x, y } }
    }

    #[getter]
    pub fn mouse(&self) -> String {
        self.core.mouse.clone()
    }

    #[getter]
    pub fn x(&self) -> u16 {
        self.core.x
    }

    #[getter]
    pub fn y(&self) -> u16 {
        self.core.y
    }

    pub fn __repr__(&self) -> String {
        format!("MouseEvent(mouse='{}', x={}, y={})", self.core.mouse, self.core.x, self.core.y)
    }
}

#[pyclass(name = "GameStateEvent", unsendable)]
#[derive(Clone)]
pub struct PyGameStateEvent {
    pub core: GameStateEvent,
}

#[pymethods]
impl PyGameStateEvent {
    #[new]
    pub fn new(game_state: String) -> Self {
        Self { core: GameStateEvent { game_state } }
    }

    #[getter]
    pub fn game_state(&self) -> String {
        self.core.game_state.clone()
    }

    pub fn __repr__(&self) -> String {
        format!("GameStateEvent(game_state='{}')", self.core.game_state)
    }
}

#[pyclass(name = "BoardEvent", unsendable)]
#[derive(Clone)]
pub struct PyBoardEvent {
    pub core: BoardEvent,
}

#[pymethods]
impl PyBoardEvent {
    #[new]
    pub fn new(board: String, row_id: u8, column_id: u8) -> Self {
        Self { core: BoardEvent { board, row_id, column_id } }
    }

    #[getter]
    pub fn board(&self) -> String {
        self.core.board.clone()
    }

    #[getter]
    pub fn row_id(&self) -> u8 {
        self.core.row_id
    }

    #[getter]
    pub fn column_id(&self) -> u8 {
        self.core.column_id
    }

    pub fn __repr__(&self) -> String {
        format!(
            "BoardEvent(board='{}', row_id={}, column_id={})",
            self.core.board, self.core.row_id, self.core.column_id
        )
    }
}

#[pyclass(name = "IndexEvent", unsendable)]
#[derive(Clone)]
pub struct PyIndexEvent {
    pub core: IndexEvent,
}

#[pymethods]
impl PyIndexEvent {
    #[new]
    pub fn new(key: String, value: Py<PyAny>, py: Python<'_>) -> PyResult<Self> {
        // 允许 Python 传入 float 或 str
        if let Ok(v) = value.extract::<f64>(py) {
            Ok(Self { core: IndexEvent { key, value: IndexValue::Number(v) } })
        } else if let Ok(v) = value.extract::<String>(py) {
            Ok(Self { core: IndexEvent { key, value: IndexValue::String(v) } })
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>(
                "value must be float or str",
            ))
        }
    }

    #[getter]
    pub fn key(&self) -> String {
        self.core.key.clone()
    }

    #[getter]
    pub fn value(&self, py: Python<'_>) -> Py<PyAny> {
        match &self.core.value {
            IndexValue::Number(f) => f.into_py_any(py).unwrap(),
            IndexValue::String(s) => s.clone().into_py_any(py).unwrap(),
        }
    }

    pub fn __repr__(&self) -> String {
        match &self.core.value {
            IndexValue::Number(f) => format!("IndexEvent(key='{}', value={})", self.core.key, f),
            IndexValue::String(s) => format!("IndexEvent(key='{}', value='{}')", self.core.key, s),
        }
    }
}


#[pyclass(name = "VideoActionStateRecorder", unsendable)]
pub struct PyVideoActionStateRecorder {
    pub core: VideoActionStateRecorder,
}

#[pymethods]
impl PyVideoActionStateRecorder {
    #[getter]
    fn get_time(&self) -> PyResult<f64> {
        Ok(self.core.time)
    }
    #[getter]
    fn get_event(&self) -> PyResult<PyEvent> {
        Ok(PyEvent {
            core: self.core.event.clone().unwrap(),
        })
    }
    // #[getter]
    // fn get_x(&self) -> PyResult<u16> {
    //     Ok(self.core.x)
    // }
    // #[getter]
    // fn get_y(&self) -> PyResult<u16> {
    //     Ok(self.core.y)
    // }
    // #[getter]
    // fn get_mouse(&self) -> PyResult<String> {
    //     Ok(self.core.mouse.clone())
    // }
    #[getter]
    fn get_useful_level(&self) -> PyResult<u8> {
        Ok(self.core.useful_level)
    }
    #[getter]
    fn get_prior_game_board(&self) -> PyResult<PyGameBoard> {
        let t = self.core.prior_game_board.as_ref().unwrap().borrow();
        Ok(PyGameBoard { core: t.clone() })
    }
    #[getter]
    fn get_next_game_board(&self) -> PyResult<PyGameBoard> {
        let t = self.core.next_game_board.as_ref().unwrap().borrow();
        Ok(PyGameBoard { core: t.clone() })
    }
    #[getter]
    fn get_comments(&self) -> PyResult<String> {
        Ok(self.core.comments.clone())
    }
    #[getter]
    fn get_path(&self) -> PyResult<f64> {
        Ok(self.core.path)
    }
    #[getter]
    fn get_c_path(&self) -> PyResult<f64> {
        Ok(self.core.c_path)
    }
    #[getter]
    fn get_e_path(&self) -> PyResult<f64> {
        Ok(self.core.e_path)
    }
    #[getter]
    fn get_mouse_state(&self) -> PyResult<usize> {
        match self.core.mouse_state {
            MouseState::UpUp => Ok(1),
            MouseState::UpDown => Ok(2),
            MouseState::UpDownNotFlag => Ok(3),
            MouseState::DownUp => Ok(4),
            MouseState::Chording => Ok(5),
            MouseState::ChordingNotFlag => Ok(6),
            MouseState::DownUpAfterChording => Ok(7),
            MouseState::Undefined => Ok(8),
        }
    }
    #[getter]
    fn get_key_dynamic_params(&self) -> PyResult<PyKeyDynamicParams> {
        Ok(PyKeyDynamicParams {
            core: self.core.key_dynamic_params.clone(),
        })
    }
}

// #[pyproto]
// impl PySequenceProtocol for PySafeBoardRow {
//     fn __getitem__(&self, key: isize) -> PyResult<i32> {
//         Ok(self.core[key as usize])
//     }
// }

// #[pyproto]
// impl PySequenceProtocol for PySafeBoard {
//     fn __getitem__(&self, key: isize) -> PyResult<PySafeBoardRow> {
//         Ok(PySafeBoardRow::new(self.core[key as usize].into_vec()))
//     }
// }

#[pyclass]
#[pyo3(name = "BaseVideo", subclass, unsendable)]
pub struct PyBaseVideo {
    pub core: BaseVideo<SafeBoard>,
}

#[pymethods]
impl PyBaseVideo {
    #[new]
    #[pyo3(
        signature = (board, cell_pixel_size = 16)
    )]
    pub fn new(board: Vec<Vec<i32>>, cell_pixel_size: u8) -> PyBaseVideo {
        let c = BaseVideo::<SafeBoard>::new(board, cell_pixel_size);
        PyBaseVideo { core: c }
    }
    // pub fn analyse(&mut self) {
    //     self.core.analyse();
    // }
    // pub fn analyse_for_features(&mut self, controller: Vec<&str>) {
    //     self.core.analyse_for_features(controller);
    // }
    pub fn generate_evf_v0_raw_data(&mut self) {
        self.core.generate_evf_v0_raw_data();
    }
    pub fn generate_evf_v2_raw_data(&mut self) {
        self.core.generate_evf_v2_raw_data();
    }
    pub fn generate_evf_v3_raw_data(&mut self) {
        self.core.generate_evf_v3_raw_data();
    }
    pub fn generate_evf_v4_raw_data(&mut self) {
        self.core.generate_evf_v4_raw_data();
    }
    pub fn save_to_evf_file(&self, file_name: &str) -> PyResult<String> {
        Ok(self.core.save_to_evf_file(file_name))
    }
    pub fn step(&mut self, e: &str, pos: (usize, usize)) {
        // println!("{:?}: '{:?}', ({:?}, {:?})", self.core.get_time(), e, pos.0, pos.1);
        self.core.step(e, pos).unwrap();
    }
    pub fn step_game_state(&mut self, e: &str) {
        self.core.step_game_state(e).unwrap();
    }
    /// Enable live calculation (default false). Reset preserves this setting.
    #[getter]
    fn get_live_pluck_enabled(&self) -> bool {
        self.core.live_pluck_enabled()
    }
    #[setter]
    fn set_live_pluck_enabled(&mut self, enabled: bool) {
        self.core.set_live_pluck_enabled(enabled);
    }
    /// None indicates disabled or background calculation still in progress.
    #[getter]
    fn get_live_pluck(&self) -> Option<f64> {
        self.core.get_live_pluck()
    }
    fn live_pluck_snapshot(&self) -> PyLivePluckSnapshot {
        PyLivePluckSnapshot { core: self.core.live_pluck_snapshot() }
    }
    pub fn reset(&mut self, row: usize, column: usize, pix_size: u8) {
        self.core.reset(row, column, pix_size);
    }
    pub fn win_then_flag_all_mine(&mut self) {
        self.core.win_then_flag_all_mine();
    }
    pub fn loss_then_open_all_mine(&mut self) {
        self.core.loss_then_open_all_mine();
    }
    pub fn draw_all_mines(&mut self) {
        self.core.draw_all_mines();
    }
    pub fn flag_all_mines(&mut self) {
        self.core.flag_all_mines();
    }
    #[getter]
    fn get_raw_data(&self) -> PyResult<Vec<u8>> {
        Ok(self.core.get_raw_data().unwrap())
    }
    #[getter]
    fn get_time(&self) -> PyResult<f64> {
        Ok(self.core.get_time())
    }
    #[getter]
    fn get_software(&self) -> PyResult<String> {
        Ok(self.core.software.clone())
    }
    #[getter]
    fn get_row(&self) -> PyResult<usize> {
        Ok(self.core.height)
    }
    #[getter]
    fn get_column(&self) -> PyResult<usize> {
        Ok(self.core.width)
    }
    #[getter]
    fn get_level(&self) -> PyResult<u8> {
        Ok(self.core.level)
    }
    #[getter]
    fn get_mode(&self) -> PyResult<u16> {
        Ok(self.core.mode)
    }
    #[getter]
    fn get_is_completed(&self) -> PyResult<bool> {
        Ok(self.core.is_completed)
    }
    #[getter]
    fn get_is_official(&self) -> PyResult<bool> {
        Ok(self.core.is_official)
    }
    #[getter]
    fn get_is_fair(&self) -> PyResult<bool> {
        Ok(self.core.is_fair)
    }
    #[getter]
    fn get_mine_num(&self) -> PyResult<usize> {
        Ok(self.core.mine_num)
    }
    #[getter]
    fn get_player_identifier(&self) -> PyResult<String> {
        Ok(self.core.player_identifier.clone())
    }
    #[getter]
    fn get_race_identifier(&self) -> PyResult<String> {
        Ok(self.core.race_identifier.clone())
    }
    #[getter]
    fn get_unique_identifier(&self) -> PyResult<String> {
        Ok(self.core.unique_identifier.clone())
    }
    #[getter]
    fn get_country(&self) -> PyResult<String> {
        Ok(self.core.country.clone())
    }
    #[getter]
    fn get_bbbv(&self) -> PyResult<usize> {
        Ok(self.core.static_params.bbbv)
    }
    #[getter]
    fn get_zini(&self) -> PyResult<usize> {
        Ok(self.core.static_params.zini)
    }
    #[getter]
    fn get_hzini(&self) -> PyResult<usize> {
        Ok(self.core.static_params.hzini)
    }
    #[getter]
    fn get_start_time(&self) -> PyResult<u64> {
        Ok(self.core.start_time)
    }
    #[getter]
    fn get_end_time(&self) -> PyResult<u64> {
        Ok(self.core.end_time)
    }
    #[getter]
    fn get_op(&self) -> PyResult<usize> {
        Ok(self.core.static_params.op)
    }
    #[getter]
    fn get_isl(&self) -> PyResult<usize> {
        Ok(self.core.static_params.isl)
    }
    #[getter]
    fn get_cell0(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell0)
    }
    #[getter]
    fn get_cell1(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell1)
    }
    #[getter]
    fn get_cell2(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell2)
    }
    #[getter]
    fn get_cell3(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell3)
    }
    #[getter]
    fn get_cell4(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell4)
    }
    #[getter]
    fn get_cell5(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell5)
    }
    #[getter]
    fn get_cell6(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell6)
    }
    #[getter]
    fn get_cell7(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell7)
    }
    #[getter]
    fn get_cell8(&self) -> PyResult<usize> {
        Ok(self.core.static_params.cell8)
    }
    #[getter]
    fn get_rtime(&self) -> PyResult<f64> {
        Ok(self.core.get_rtime().unwrap())
    }
    #[getter]
    fn get_rtime_ms(&self) -> PyResult<u32> {
        Ok(self.core.get_rtime_ms().unwrap())
    }
    #[getter]
    fn get_etime(&self) -> PyResult<f64> {
        Ok(self.core.get_etime().unwrap())
    }
    #[getter]
    pub fn get_video_start_time(&self) -> PyResult<f64> {
        Ok(self.core.get_video_start_time().unwrap())
    }
    #[getter]
    pub fn get_video_end_time(&self) -> PyResult<f64> {
        Ok(self.core.get_video_end_time().unwrap())
    }
    #[getter]
    fn get_bbbv_s(&self) -> PyResult<f64> {
        Ok(self.core.get_bbbv_s().unwrap())
    }
    #[getter]
    fn get_stnb(&self) -> PyResult<f64> {
        Ok(self.core.get_stnb().unwrap())
    }
    #[getter]
    fn get_rqp(&self) -> PyResult<f64> {
        Ok(self.core.get_rqp().unwrap())
    }
    #[getter]
    fn get_qg(&self) -> PyResult<f64> {
        Ok(self.core.get_qg().unwrap())
    }
    #[getter]
    fn get_left(&self) -> PyResult<usize> {
        Ok(self.core.get_left())
    }
    #[getter]
    fn get_right(&self) -> PyResult<usize> {
        Ok(self.core.get_right())
    }
    #[getter]
    fn get_double(&self) -> PyResult<usize> {
        Ok(self.core.get_double())
    }
    #[getter]
    fn get_cl(&self) -> PyResult<usize> {
        Ok(self.core.get_cl())
    }
    #[getter]
    fn get_flag(&self) -> PyResult<usize> {
        Ok(self.core.get_flag())
    }
    #[getter]
    fn get_nf(&self) -> Option<bool> {
        self.core.nf
    }
    #[getter]
    fn get_bbbv_solved(&self) -> PyResult<usize> {
        Ok(self.core.get_bbbv_solved().unwrap())
    }
    #[getter]
    fn get_bbbv_solved_left(&self) -> PyResult<usize> {
        Ok(self.core.get_bbbv_solved_left().unwrap())
    }
    #[getter]
    fn get_bbbv_solved_chord(&self) -> PyResult<usize> {
        Ok(self.core.get_bbbv_solved_chord().unwrap())
    }
    #[getter]
    fn get_lce(&self) -> PyResult<usize> {
        Ok(self.core.get_lce().unwrap())
    }
    #[getter]
    fn get_rce(&self) -> PyResult<usize> {
        Ok(self.core.get_rce().unwrap())
    }
    #[getter]
    fn get_dce(&self) -> PyResult<usize> {
        Ok(self.core.get_dce().unwrap())
    }
    #[getter]
    fn get_ce(&self) -> PyResult<usize> {
        Ok(self.core.get_ce().unwrap())
    }
    #[getter]
    fn get_left_s(&self) -> PyResult<f64> {
        Ok(self.core.get_left_s())
    }
    #[getter]
    fn get_right_s(&self) -> PyResult<f64> {
        Ok(self.core.get_right_s())
    }
    #[getter]
    fn get_double_s(&self) -> PyResult<f64> {
        Ok(self.core.get_double_s())
    }
    #[getter]
    fn get_cl_s(&self) -> PyResult<f64> {
        Ok(self.core.get_cl_s())
    }
    #[getter]
    fn get_flag_s(&self) -> PyResult<f64> {
        Ok(self.core.get_flag_s())
    }
    #[getter]
    fn get_path(&self) -> PyResult<f64> {
        Ok(self.core.get_path())
    }
    #[getter]
    fn get_c_path(&self) -> PyResult<f64> {
        Ok(self.core.get_c_path())
    }
    #[getter]
    fn get_e_path(&self) -> PyResult<f64> {
        Ok(self.core.get_e_path())
    }
    #[getter]
    fn get_ce_s(&self) -> PyResult<f64> {
        Ok(self.core.get_ce_s().unwrap())
    }
    #[getter]
    fn get_ioe(&self) -> PyResult<f64> {
        Ok(self.core.get_ioe().unwrap())
    }
    #[getter]
    fn get_thrp(&self) -> PyResult<f64> {
        Ok(self.core.get_thrp().unwrap())
    }
    #[getter]
    fn get_corr(&self) -> PyResult<f64> {
        Ok(self.core.get_corr().unwrap())
    }
    #[getter]
    fn get_pluck(&mut self) -> PyResult<f64> {
        Ok(self.core.get_pluck().unwrap())
    }
    #[getter]
    fn get_optimal_clicks(&mut self) -> PyResult<usize> {
        self.core.get_optimal_clicks().map_err(|_| {
            pyo3::exceptions::PyRuntimeError::new_err(
                "optimal clicks is unavailable before the game ends",
            )
        })
    }
    #[getter]
    fn get_luck(&mut self) -> PyResult<f64> {
        Ok(self.core.get_luck().unwrap())
    }
    #[getter]
    fn get_expected_bbbv_solved_per_attempt(&mut self) -> PyResult<f64> {
        Ok(self.core.get_expected_bbbv_solved_per_attempt().unwrap())
    }
    #[getter]
    fn get_expected_bbbv_solved_per_win(&mut self) -> PyResult<f64> {
        Ok(self.core.get_expected_bbbv_solved_per_win().unwrap())
    }
    #[getter]
    fn get_expected_time_per_attempt(&mut self) -> PyResult<f64> {
        Ok(self.core.get_expected_time_per_attempt().unwrap())
    }
    #[getter]
    fn get_expected_time_per_win(&mut self) -> PyResult<f64> {
        Ok(self.core.get_expected_time_per_win().unwrap())
    }
    // #[getter]
    // fn get_events_len(&self) -> PyResult<usize> {
    //     Ok(self.core.video_action_state_recorder.len())
    // }
    #[getter]
    fn get_events(&self) -> PyResult<Vec<PyVideoActionStateRecorder>> {
        Ok(self
            .core
            .video_action_state_recorder
            .iter()
            .map(|x| PyVideoActionStateRecorder { core: x.clone() })
            .collect())
    }
    /// 列式返回不含 mv 的鼠标按键事件：time、mouse、x、y、useful_level、mouse_state。
    pub fn click_events(
        &self,
    ) -> (Vec<f64>, Vec<String>, Vec<u16>, Vec<u16>, Vec<u8>, Vec<usize>) {
        collect_mouse_events(&self.core, false)
    }
    /// 列式返回全部 Event::Mouse（含 mv 与 l/r/m 半事件）：time、mouse、x、y、useful_level、mouse_state。
    pub fn mouse_events(
        &self,
    ) -> (Vec<f64>, Vec<String>, Vec<u16>, Vec<u16>, Vec<u8>, Vec<usize>) {
        collect_mouse_events(&self.core, true)
    }
    /// 与 click_events() 严格对齐：每条点击执行前、执行后的局面在 game_board_stream 中的下标。
    pub fn click_board_mapping(&self) -> (Vec<usize>, Vec<usize>) {
        collect_click_board_mapping(&self.core)
    }
    #[getter]
    fn get_game_board_stream(&self) -> PyResult<Vec<PyGameBoard>> {
        Ok(collect_game_board_stream(&self.core))
    }
    #[getter]
    pub fn get_current_event_id(&self) -> PyResult<usize> {
        Ok(self.core.current_event_id)
    }
    #[setter]
    pub fn set_current_event_id(&mut self, id: usize) {
        self.core.current_event_id = id
    }
    // 这个方法与强可猜、弱可猜、埋雷有关
    #[setter]
    pub fn set_board(&mut self, board: Vec<Vec<i32>>) -> PyResult<()> {
        self.core.set_board(board).map(|_| ()).map_err(|_| {
            pyo3::exceptions::PyValueError::new_err("invalid board dimensions or game state")
        })
    }
    #[getter]
    fn get_board(&self) -> PyResult<PySafeBoard> {
        let t = PySafeBoard::new(self.core.minesweeper_board.board.into_vec_vec());
        Ok(t)
    }
    #[getter]
    pub fn get_game_board(&self) -> PyResult<Vec<Vec<i32>>> {
        Ok(self.core.get_game_board())
    }
    #[getter]
    pub fn get_game_board_poss(&mut self) -> PyResult<Vec<Vec<f64>>> {
        Ok(self.core.get_game_board_poss())
    }
    #[getter]
    pub fn get_mouse_state(&self) -> PyResult<usize> {
        Ok(self.core.get_mouse_state())
    }
    /// 局面状态
    #[getter]
    pub fn get_game_board_state(&self) -> PyResult<usize> {
        match self.core.game_board_state {
            GameBoardState::Ready => Ok(1),
            GameBoardState::Playing => Ok(2),
            GameBoardState::Win => Ok(3),
            GameBoardState::Loss => Ok(4),
            GameBoardState::PreFlaging => Ok(5),
            GameBoardState::Display => Ok(6),
        }
    }
    #[getter]
    pub fn get_x_y(&self) -> PyResult<(u16, u16)> {
        Ok(self.core.get_x_y().unwrap())
    }
    #[getter]
    pub fn get_checksum(&self) -> PyResult<Vec<u8>> {
        Ok(self.core.get_checksum().unwrap())
    }
    #[setter]
    pub fn set_video_playing_pix_size(&mut self, pix_size: u8) {
        self.core.set_video_playing_pix_size(pix_size);
    }
    #[setter]
    pub fn set_current_time(&mut self, time: f64) {
        self.core.set_current_time(time);
    }
    #[setter]
    pub fn set_use_question(&mut self, use_question: bool) {
        self.core.set_use_question(use_question).unwrap();
    }
    #[setter]
    pub fn set_use_cursor_pos_lim(&mut self, use_cursor_pos_lim: bool) {
        self.core
            .set_use_cursor_pos_lim(use_cursor_pos_lim)
            .unwrap();
    }
    #[setter]
    pub fn set_use_auto_replay(&mut self, use_auto_replay: bool) {
        self.core.set_use_auto_replay(use_auto_replay).unwrap();
    }
    #[setter]
    pub fn set_is_official(&mut self, is_official: bool) {
        self.core.set_is_official(is_official).unwrap();
    }
    #[setter]
    pub fn set_is_fair(&mut self, is_fair: bool) {
        self.core.set_is_fair(is_fair).unwrap();
    }
    #[setter]
    pub fn set_mode(&mut self, mode: u16) {
        self.core.set_mode(mode).unwrap();
    }
    #[setter]
    pub fn set_software(&mut self, software: String) {
        self.core.set_software(software).unwrap();
    }
    #[setter]
    pub fn set_player_identifier(&mut self, player_identifier: String) {
        self.core.set_player_identifier(player_identifier).unwrap();
    }
    #[setter]
    pub fn set_race_identifier(&mut self, race_identifier: String) {
        self.core.set_race_identifier(race_identifier).unwrap();
    }
    #[setter]
    pub fn set_unique_identifier(&mut self, unique_identifier: String) {
        self.core
            .set_unique_identifier(unique_identifier)
            .unwrap();
    }
    #[setter]
    pub fn set_country(&mut self, country: String) {
        self.core.set_country(country).unwrap();
    }
    #[setter]
    pub fn set_device_uuid(&mut self, device_uuid: Vec<u8>) {
        self.core.set_device_uuid(device_uuid).unwrap();
    }
    #[setter]
    pub fn set_checksum(&mut self, checksum: Vec<u8>) {
        self.core.set_checksum(checksum).unwrap();
    }
    #[setter]
    pub fn set_pix_size(&mut self, pix_size: u8) {
        self.core.set_pix_size(pix_size).unwrap();
    }
}
