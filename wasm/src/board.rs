// use crate::board;
use crate::transfor::{js_value_to_vec_vec, vec_vec_to_js_value};
use crate::validity_report::ValidityReport;
use js_sys::{Array, Object, Reflect};
use ms;
use ms::videos::base_video::{BaseVideo as CoreBaseVideo, NewBaseVideo2};
use ms::videos::types::Event as CoreEvent;
use ms::videos::NewSomeVideo2;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsValue;

fn mouse_state_code(s: &ms::MouseState) -> usize {
    match s {
        ms::MouseState::UpUp => 1,
        ms::MouseState::UpDown => 2,
        ms::MouseState::UpDownNotFlag => 3,
        ms::MouseState::DownUp => 4,
        ms::MouseState::Chording => 5,
        ms::MouseState::ChordingNotFlag => 6,
        ms::MouseState::DownUpAfterChording => 7,
        ms::MouseState::Undefined => 8,
    }
}

/// 列式导出鼠标事件。include_mv=false 对应 click_events()，true 对应 mouse_events()。
fn collect_mouse_events(core: &CoreBaseVideo<Vec<Vec<i32>>>, include_mv: bool) -> JsValue {
    let times = Array::new();
    let mouses = Array::new();
    let xs = Array::new();
    let ys = Array::new();
    let useful_levels = Array::new();
    let mouse_states = Array::new();
    for e in &core.video_action_state_recorder {
        if let Some(CoreEvent::Mouse(m)) = &e.event {
            if !include_mv && m.mouse == "mv" {
                continue;
            }
            times.push(&JsValue::from_f64(e.time));
            mouses.push(&JsValue::from_str(&m.mouse));
            xs.push(&JsValue::from_f64(m.x as f64));
            ys.push(&JsValue::from_f64(m.y as f64));
            useful_levels.push(&JsValue::from_f64(e.useful_level as f64));
            mouse_states.push(&JsValue::from_f64(mouse_state_code(&e.mouse_state) as f64));
        }
    }
    let obj = Object::new();
    Reflect::set(&obj, &JsValue::from_str("time"), &times).unwrap();
    Reflect::set(&obj, &JsValue::from_str("mouse"), &mouses).unwrap();
    Reflect::set(&obj, &JsValue::from_str("x"), &xs).unwrap();
    Reflect::set(&obj, &JsValue::from_str("y"), &ys).unwrap();
    Reflect::set(&obj, &JsValue::from_str("useful_level"), &useful_levels).unwrap();
    Reflect::set(&obj, &JsValue::from_str("mouse_state"), &mouse_states).unwrap();
    obj.into()
}

/// 与 click_events() 严格对齐的点击前后局面下标。
fn collect_click_board_mapping(core: &CoreBaseVideo<Vec<Vec<i32>>>) -> JsValue {
    let mut ptr_to_idx: HashMap<usize, usize> = HashMap::new();
    for (i, b) in core.game_board_stream().iter().enumerate() {
        ptr_to_idx.insert(Rc::as_ptr(b) as *const () as usize, i);
    }
    let prior = Array::new();
    let next = Array::new();
    for e in &core.video_action_state_recorder {
        if let Some(CoreEvent::Mouse(m)) = &e.event {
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
            prior.push(&JsValue::from_f64(p as f64));
            next.push(&JsValue::from_f64(n as f64));
        }
    }
    let obj = Object::new();
    Reflect::set(&obj, &JsValue::from_str("prior"), &prior).unwrap();
    Reflect::set(&obj, &JsValue::from_str("next"), &next).unwrap();
    obj.into()
}

/// 局面流的六字段轻量投影，不缓存。
fn collect_game_board_stream(core: &CoreBaseVideo<Vec<Vec<i32>>>) -> JsValue {
    let array = Array::new();
    for b in core.game_board_stream() {
        array.push(&JsValue::from(GameBoard { core: b.borrow().project() }));
    }
    array.into()
}

#[wasm_bindgen]
pub struct Board {
    core: ms::Board,
}

#[wasm_bindgen]
impl Board {
    #[wasm_bindgen(constructor)]
    pub fn new(board: JsValue) -> Board {
        let c = ms::Board::new(js_value_to_vec_vec(board));
        Board { core: c }
    }
    #[wasm_bindgen(getter = bbbv)]
    pub fn get_bbbv(&mut self) -> usize {
        self.core.get_bbbv()
    }
    #[wasm_bindgen(getter = op)]
    pub fn get_op(&mut self) -> usize {
        self.core.get_op()
    }
    #[wasm_bindgen(getter = isl)]
    pub fn get_isl(&mut self) -> usize {
        self.core.get_isl()
    }
    #[wasm_bindgen(getter = cell0)]
    pub fn get_cell0(&mut self) -> usize {
        self.core.get_cell0()
    }
    #[wasm_bindgen(getter = cell1)]
    pub fn get_cell1(&mut self) -> usize {
        self.core.get_cell1()
    }
    #[wasm_bindgen(getter = cell2)]
    pub fn get_cell2(&mut self) -> usize {
        self.core.get_cell2()
    }
    #[wasm_bindgen(getter = cell3)]
    pub fn get_cell3(&mut self) -> usize {
        self.core.get_cell3()
    }
    #[wasm_bindgen(getter = cell4)]
    pub fn get_cell4(&mut self) -> usize {
        self.core.get_cell4()
    }
    #[wasm_bindgen(getter = cell5)]
    pub fn get_cell5(&mut self) -> usize {
        self.core.get_cell5()
    }
    #[wasm_bindgen(getter = cell6)]
    pub fn get_cell6(&mut self) -> usize {
        self.core.get_cell6()
    }
    #[wasm_bindgen(getter = cell7)]
    pub fn get_cell7(&mut self) -> usize {
        self.core.get_cell7()
    }
    #[wasm_bindgen(getter = cell8)]
    pub fn get_cell8(&mut self) -> usize {
        self.core.get_cell8()
    }
}

#[wasm_bindgen]
pub struct GameBoard {
    core: ms::GameBoard,
}

#[wasm_bindgen]
impl GameBoard {
    #[wasm_bindgen(constructor)]
    pub fn new(mine_num: usize) -> GameBoard {
        let c = ms::GameBoard::new(mine_num);
        GameBoard { core: c }
    }
    #[wasm_bindgen(setter = game_board)]
    pub fn set_game_board(&mut self, js_board: JsValue) {
        let board = js_value_to_vec_vec(js_board);
        self.core.set_game_board(&board);
    }
    #[wasm_bindgen(getter = game_board)]
    pub fn get_game_board(&mut self) -> JsValue {
        vec_vec_to_js_value(self.core.game_board.clone())
    }
    #[wasm_bindgen(getter = poss)]
    pub fn get_poss(&mut self) -> JsValue {
        vec_vec_to_js_value(self.core.get_poss().to_vec())
    }
    #[wasm_bindgen(getter = basic_not_mine)]
    pub fn get_basic_not_mine(&mut self) -> JsValue {
        let ps = self.core.get_basic_not_mine().to_vec();
        let outer_array = Array::new_with_length(ps.len() as u32);
        for (i, (a, b)) in ps.iter().enumerate() {
            let inner_array = Array::new_with_length(2);
            inner_array.set(0, JsValue::from(*a));
            inner_array.set(1, JsValue::from(*b));
            outer_array.set(i as u32, inner_array.into());
        }
        outer_array.into()
    }
    #[wasm_bindgen(getter = basic_is_mine)]
    pub fn get_basic_is_mine(&mut self) -> JsValue {
        let ps = self.core.get_basic_is_mine().to_vec();
        let outer_array = Array::new_with_length(ps.len() as u32);
        for (i, (a, b)) in ps.iter().enumerate() {
            let inner_array = Array::new_with_length(2);
            inner_array.set(0, JsValue::from(*a));
            inner_array.set(1, JsValue::from(*b));
            outer_array.set(i as u32, inner_array.into());
        }
        outer_array.into()
    }
    #[wasm_bindgen(getter = enum_not_mine)]
    pub fn get_enum_not_mine(&mut self) -> JsValue {
        let ps = self.core.get_enum_not_mine().to_vec();
        let outer_array = Array::new_with_length(ps.len() as u32);
        for (i, (a, b)) in ps.iter().enumerate() {
            let inner_array = Array::new_with_length(2);
            inner_array.set(0, JsValue::from(*a));
            inner_array.set(1, JsValue::from(*b));
            outer_array.set(i as u32, inner_array.into());
        }
        outer_array.into()
    }
    #[wasm_bindgen(getter = enum_is_mine)]
    pub fn get_enum_is_mine(&mut self) -> JsValue {
        let ps = self.core.get_enum_is_mine().to_vec();
        let outer_array = Array::new_with_length(ps.len() as u32);
        for (i, (a, b)) in ps.iter().enumerate() {
            let inner_array = Array::new_with_length(2);
            inner_array.set(0, JsValue::from(*a));
            inner_array.set(1, JsValue::from(*b));
            outer_array.set(i as u32, inner_array.into());
        }
        outer_array.into()
    }
}

// 局面自动机
#[wasm_bindgen]
pub struct MinesweeperBoard {
    core: ms::MinesweeperBoard<Vec<Vec<i32>>>,
}

#[wasm_bindgen(getter_with_clone)]
pub struct CursorPos {
    pub x: u16,
    pub y: u16,
}

#[wasm_bindgen]
impl MinesweeperBoard {
    #[wasm_bindgen(constructor)]
    pub fn new(board: JsValue) -> MinesweeperBoard {
        let board = js_value_to_vec_vec(board);
        MinesweeperBoard {
            core: ms::MinesweeperBoard::new(board),
        }
    }
    pub fn step(&mut self, e: &str, x: usize, y: usize) {
        self.core.step(e, (x, y)).unwrap();
    }
    pub fn step_flow(&mut self, js_operation: JsValue) {
        let array_operation = Array::from(&js_operation);
        let operation = array_operation
            .iter()
            .map(|item| {
                let item_array = Array::from(&item);
                let key = item_array.get(0);
                let value = Array::from(&item_array.get(1));
                let key_str = key.as_string().unwrap();
                let x = value.get(0).as_f64().unwrap() as usize;
                let y = value.get(1).as_f64().unwrap() as usize;

                (key_str, (x, y))
            })
            .collect();
        self.core.step_flow(&operation).unwrap();
    }
    // 这个方法与强可猜、弱可猜有关
    #[wasm_bindgen(setter = board)]
    pub fn set_board(&mut self, board: JsValue) {
        self.core.board = js_value_to_vec_vec(board);
    }
    // 直接设置游戏局面是不安全的！但在一些游戏中，结束时需要修改再展示
    #[wasm_bindgen(setter = game_board)]
    pub fn set_game_board(&mut self, js_board: JsValue) {
        self.core.game_board = js_value_to_vec_vec(js_board);
    }
    #[wasm_bindgen(getter = board)]
    pub fn get_board(&self) -> JsValue {
        vec_vec_to_js_value(self.core.board.clone())
    }
    #[wasm_bindgen(getter = game_board)]
    pub fn get_game_board(&self) -> JsValue {
        vec_vec_to_js_value(self.core.game_board.clone())
    }
    #[wasm_bindgen(getter = left)]
    pub fn get_left(&self) -> u32 {
        self.core.left as u32
    }
    #[wasm_bindgen(getter = right)]
    pub fn get_right(&self) -> u32 {
        self.core.right as u32
    }
    #[wasm_bindgen(getter = double)]
    pub fn get_double(&self) -> u32 {
        self.core.double as u32
    }
    #[wasm_bindgen(getter = ce)]
    pub fn get_ce(&self) -> u32 {
        (self.core.lce + self.core.rce + self.core.dce) as u32
    }
    #[wasm_bindgen(getter = lce)]
    pub fn get_lce(&self) -> u32 {
        self.core.lce as u32
    }
    #[wasm_bindgen(getter = rce)]
    pub fn get_rce(&self) -> u32 {
        self.core.rce as u32
    }
    #[wasm_bindgen(getter = dce)]
    pub fn get_dce(&self) -> u32 {
        self.core.dce as u32
    }
    #[wasm_bindgen(getter = flag)]
    pub fn get_flag(&self) -> u32 {
        self.core.flag as u32
    }
    #[wasm_bindgen(getter = bbbv_solved)]
    pub fn get_bbbv_solved(&self) -> u32 {
        self.core.get_bbbv_solved() as u32
    }
    #[wasm_bindgen(getter = bbbv_solved_left)]
    pub fn get_bbbv_solved_left(&self) -> u32 {
        self.core.bbbv_solved_left as u32
    }
    #[wasm_bindgen(getter = bbbv_solved_chord)]
    pub fn get_bbbv_solved_chord(&self) -> u32 {
        self.core.bbbv_solved_chord as u32
    }
    #[wasm_bindgen(getter = row)]
    pub fn get_row(&self) -> u32 {
        self.core.row as u32
    }
    #[wasm_bindgen(getter = column)]
    pub fn get_column(&self) -> u32 {
        self.core.column as u32
    }
    #[wasm_bindgen(getter = game_board_state)]
    pub fn get_game_board_state(&self) -> u32 {
        match self.core.game_board_state {
            ms::GameBoardState::Ready => 1,
            ms::GameBoardState::Playing => 2,
            ms::GameBoardState::Win => 3,
            ms::GameBoardState::Loss => 4,
            ms::GameBoardState::PreFlaging => 5,
            ms::GameBoardState::Display => 6,
        }
    }
    #[wasm_bindgen(getter = mouse_state)]
    pub fn get_mouse_state(&self) -> u32 {
        match self.core.mouse_state {
            ms::MouseState::UpUp => 1,
            ms::MouseState::UpDown => 2,
            ms::MouseState::UpDownNotFlag => 3,
            ms::MouseState::DownUp => 4,
            ms::MouseState::Chording => 5,
            ms::MouseState::ChordingNotFlag => 6,
            ms::MouseState::DownUpAfterChording => 7,
            ms::MouseState::Undefined => 8,
        }
    }
}

#[wasm_bindgen]
pub struct KeyDynamicParams {
    core: ms::KeyDynamicParams,
}

#[wasm_bindgen]
impl KeyDynamicParams {
    #[wasm_bindgen(getter = left)]
    pub fn get_left(&self) -> usize {
        self.core.left
    }
    #[wasm_bindgen(getter = right)]
    pub fn get_right(&self) -> usize {
        self.core.right
    }
    #[wasm_bindgen(getter = double)]
    pub fn get_double(&self) -> usize {
        self.core.double
    }
    #[wasm_bindgen(getter = lce)]
    pub fn get_lce(&self) -> usize {
        self.core.lce
    }
    #[wasm_bindgen(getter = rce)]
    pub fn get_rce(&self) -> usize {
        self.core.rce
    }
    #[wasm_bindgen(getter = dce)]
    pub fn get_dce(&self) -> usize {
        self.core.dce
    }
    #[wasm_bindgen(getter = flag)]
    pub fn get_flag(&self) -> usize {
        self.core.flag
    }
    #[wasm_bindgen(getter = bbbv_solved)]
    pub fn get_bbbv_solved(&self) -> usize {
        self.core.get_bbbv_solved()
    }
    #[wasm_bindgen(getter = bbbv_solved_left)]
    pub fn get_bbbv_solved_left(&self) -> usize {
        self.core.bbbv_solved_left
    }
    #[wasm_bindgen(getter = bbbv_solved_chord)]
    pub fn get_bbbv_solved_chord(&self) -> usize {
        self.core.bbbv_solved_chord
    }
    #[wasm_bindgen(getter = op_solved)]
    pub fn get_op_solved(&self) -> usize {
        self.core.op_solved
    }
    #[wasm_bindgen(getter = isl_solved)]
    pub fn get_isl_solved(&self) -> usize {
        self.core.isl_solved
    }
    #[wasm_bindgen(getter = pluck)]
    pub fn get_pluck(&self) -> f64 {
        self.core.pluck
    }
    #[wasm_bindgen(getter = luck)]
    pub fn get_luck(&self) -> f64 {
        self.core.get_luck()
    }
    #[wasm_bindgen(getter = expected_bbbv_solved_per_attempt)]
    pub fn get_expected_bbbv_solved_per_attempt(&self) -> f64 {
        self.core.expected_bbbv_solved_per_attempt
    }
    #[wasm_bindgen(getter = expected_bbbv_solved_per_win)]
    pub fn get_expected_bbbv_solved_per_win(&self) -> f64 {
        self.core.expected_bbbv_solved_per_win
    }
    #[wasm_bindgen(getter = expected_time_per_attempt)]
    pub fn get_expected_time_per_attempt(&self) -> f64 {
        self.core.expected_time_per_attempt
    }
    #[wasm_bindgen(getter = expected_time_per_win)]
    pub fn get_expected_time_per_win(&self) -> f64 {
        self.core.expected_time_per_win
    }
}

#[wasm_bindgen]
pub struct MouseEvent {
    core: ms::MouseEvent,
}

#[wasm_bindgen]
impl MouseEvent {
    #[wasm_bindgen(constructor)]
    pub fn new(mouse: String, x: u16, y: u16) -> Self {
        Self {
            core: ms::MouseEvent { mouse, x, y },
        }
    }
    #[wasm_bindgen(getter = mouse)]
    pub fn get_mouse(&self) -> String {
        self.core.mouse.clone()
    }
    #[wasm_bindgen(getter = x)]
    pub fn get_x(&self) -> u16 {
        self.core.x
    }
    #[wasm_bindgen(getter = y)]
    pub fn get_y(&self) -> u16 {
        self.core.y
    }
}

#[wasm_bindgen]
pub struct GameStateEvent {
    core: ms::GameStateEvent,
}

#[wasm_bindgen]
impl GameStateEvent {
    #[wasm_bindgen(constructor)]
    pub fn new(game_state: String) -> Self {
        Self {
            core: ms::GameStateEvent { game_state },
        }
    }
    #[wasm_bindgen(getter = game_state)]
    pub fn get_game_state(&self) -> String {
        self.core.game_state.clone()
    }
}

#[wasm_bindgen]
pub struct BoardEvent {
    core: ms::BoardEvent,
}

#[wasm_bindgen]
impl BoardEvent {
    #[wasm_bindgen(constructor)]
    pub fn new(board: String, row_id: u8, column_id: u8) -> Self {
        Self {
            core: ms::BoardEvent {
                board,
                row_id,
                column_id,
            },
        }
    }
    #[wasm_bindgen(getter = board)]
    pub fn get_board(&self) -> String {
        self.core.board.clone()
    }
    #[wasm_bindgen(getter = row_id)]
    pub fn get_row_id(&self) -> u8 {
        self.core.row_id
    }
    #[wasm_bindgen(getter = column_id)]
    pub fn get_column_id(&self) -> u8 {
        self.core.column_id
    }
}

#[wasm_bindgen]
pub struct IndexEvent {
    core: ms::IndexEvent,
}

#[wasm_bindgen]
impl IndexEvent {
    #[wasm_bindgen(constructor)]
    pub fn new(key: String, value: JsValue) -> Self {
        // number
        if let Some(v) = value.as_f64() {
            Self {
                core: ms::IndexEvent {
                    key,
                    value: ms::IndexValue::Number(v),
                },
            }
        }
        // string
        else if let Some(v) = value.as_string() {
            Self {
                core: ms::IndexEvent {
                    key,
                    value: ms::IndexValue::String(v),
                },
            }
        } else {
            panic!("value must be float or str")
        }
    }
    #[wasm_bindgen(getter = key)]
    pub fn get_key(&self) -> String {
        self.core.key.clone()
    }

    #[wasm_bindgen(getter = value)]
    pub fn get_value(&self) -> JsValue {
        match &self.core.value {
            ms::IndexValue::Number(f) => JsValue::from_f64(*f),
            ms::IndexValue::String(s) => JsValue::from_str(s),
        }
    }
}

#[wasm_bindgen]
pub struct Event {
    core: ms::Event,
}

#[wasm_bindgen]
impl Event {
    pub fn is_mouse(&self) -> bool {
        matches!(self.core, ms::Event::Mouse(_))
    }
    pub fn is_game_state(&self) -> bool {
        matches!(self.core, ms::Event::GameState(_))
    }
    pub fn is_board(&self) -> bool {
        matches!(self.core, ms::Event::Board(_))
    }
    pub fn is_index(&self) -> bool {
        matches!(self.core, ms::Event::Index(_))
    }
    pub fn unwrap_mouse(&self) -> MouseEvent {
        match &self.core {
            ms::Event::Mouse(e) => MouseEvent { core: e.clone() },
            _ => panic!("Not a mouse event"),
        }
    }

    pub fn unwrap_board(&self) -> BoardEvent {
        match &self.core {
            ms::Event::Board(e) => BoardEvent { core: e.clone() },
            _ => panic!("Not a board event"),
        }
    }

    pub fn unwrap_index(&self) -> IndexEvent {
        match &self.core {
            ms::Event::Index(e) => IndexEvent { core: e.clone() },
            _ => panic!("Not an index event"),
        }
    }

    pub fn unwrap_game_state(&self) -> GameStateEvent {
        match &self.core {
            ms::Event::GameState(e) => GameStateEvent { core: e.clone() },
            _ => panic!("Not a game state event"),
        }
    }
}

#[wasm_bindgen]
pub struct VideoActionStateRecorder {
    core: ms::VideoActionStateRecorder,
}

#[wasm_bindgen]
impl VideoActionStateRecorder {
    #[wasm_bindgen(getter = time)]
    pub fn get_time(&self) -> f64 {
        self.core.time
    }
    #[wasm_bindgen(getter = event)]
    pub fn get_event(&self) -> Event {
        Event {
            core: self.core.event.clone().unwrap(),
        }
    }
    #[wasm_bindgen(getter = useful_level)]
    pub fn get_useful_level(&self) -> u8 {
        self.core.useful_level
    }
    #[wasm_bindgen(getter = prior_game_board)]
    pub fn get_prior_game_board(&self) -> GameBoard {
        let t = self.core.prior_game_board.as_ref().unwrap().borrow();
        GameBoard { core: t.clone() }
    }
    #[wasm_bindgen(getter = next_game_board)]
    pub fn get_next_game_board(&self) -> GameBoard {
        let t = self.core.next_game_board.as_ref().unwrap().borrow();
        GameBoard { core: t.clone() }
    }
    #[wasm_bindgen(getter = comments)]
    pub fn get_comments(&self) -> String {
        self.core.comments.clone()
    }
    #[wasm_bindgen(getter = path)]
    pub fn get_path(&self) -> f64 {
        self.core.path
    }
    #[wasm_bindgen(getter = c_path)]
    pub fn get_c_path(&self) -> f64 {
        self.core.c_path
    }
    #[wasm_bindgen(getter = e_path)]
    pub fn get_e_path(&self) -> f64 {
        self.core.e_path
    }
    #[wasm_bindgen(getter = mouse_state)]
    pub fn get_mouse_state(&self) -> usize {
        match self.core.mouse_state {
            ms::MouseState::UpUp => 1,
            ms::MouseState::UpDown => 2,
            ms::MouseState::UpDownNotFlag => 3,
            ms::MouseState::DownUp => 4,
            ms::MouseState::Chording => 5,
            ms::MouseState::ChordingNotFlag => 6,
            ms::MouseState::DownUpAfterChording => 7,
            ms::MouseState::Undefined => 8,
        }
    }
    #[wasm_bindgen(getter = key_dynamic_params)]
    pub fn get_key_dynamic_params(&self) -> KeyDynamicParams {
        KeyDynamicParams {
            core: self.core.key_dynamic_params.clone(),
        }
    }
}

// 定义宏，生成所有类型录像的子类
macro_rules! generate_video {
    ($($some_video:ident),*) => {
        $(
            #[wasm_bindgen(inspectable)]
            pub struct $some_video {
                core: ms::$some_video,
            }
            #[wasm_bindgen]
            impl $some_video {
                #[wasm_bindgen(constructor)]
                pub fn new(data: Box<[u8]>, file_name: &str) -> $some_video {
                    let data = data.into_vec();
                    $some_video {
                        core: ms::$some_video::new(data, file_name),
                    }
                }
                pub fn parse(&mut self) -> Result<(), JsValue> {
                    // 返回 Err 而不是 panic：wasm-bindgen 会把 Err 转成可捕获的 JS 异常，
                    // 且不会在 &mut self 借期内展开，调用方 catch 后仍可安全调用 free()。
                    self.core
                        .parse()
                        .map_err(|e| JsValue::from_str(&format!("failed to parse video: {e}")))
                }
                pub fn analyse(&mut self) {
                    self.core.data.analyse();
                }
                pub fn analyse_for_features(&mut self, f: Vec<String>) {
                    let refs: Vec<&str> = f.iter().map(|s| s.as_str()).collect();
                    self.core.data.analyse_for_features(&refs);
                }
                #[wasm_bindgen(getter = pluck)]
                pub fn get_pluck(&mut self) -> f64 {
                    self.core.data.get_pluck().unwrap()
                }
                #[wasm_bindgen(getter = optimal_clicks)]
                pub fn get_optimal_clicks(&mut self) -> usize {
                    self.core.data.get_optimal_clicks().unwrap()
                }
                #[wasm_bindgen(getter = luck)]
                pub fn get_luck(&mut self) -> f64 {
                    self.core.data.get_luck().unwrap()
                }
                #[wasm_bindgen(getter = expected_bbbv_solved_per_attempt)]
                pub fn get_expected_bbbv_solved_per_attempt(&mut self) -> f64 {
                    self.core.data.get_expected_bbbv_solved_per_attempt().unwrap()
                }
                #[wasm_bindgen(getter = expected_bbbv_solved_per_win)]
                pub fn get_expected_bbbv_solved_per_win(&mut self) -> f64 {
                    self.core.data.get_expected_bbbv_solved_per_win().unwrap()
                }
                #[wasm_bindgen(getter = expected_time_per_attempt)]
                pub fn get_expected_time_per_attempt(&mut self) -> f64 {
                    self.core.data.get_expected_time_per_attempt().unwrap()
                }
                #[wasm_bindgen(getter = expected_time_per_win)]
                pub fn get_expected_time_per_win(&mut self) -> f64 {
                    self.core.data.get_expected_time_per_win().unwrap()
                }
                #[wasm_bindgen(getter = raw_data)]
                pub fn get_raw_data(&self) -> Vec<u8> {
                    self.core.data.get_raw_data().unwrap()
                }
                #[wasm_bindgen(getter = software)]
                pub fn get_software(&self) -> String {
                    self.core.data.software.clone()
                }
                #[wasm_bindgen(getter = row)]
                pub fn get_row(&self) -> usize {
                    self.core.data.height
                }
                #[wasm_bindgen(getter = column)]
                pub fn get_column(&self) -> usize {
                    self.core.data.width
                }
                #[wasm_bindgen(getter = level)]
                pub fn get_level(&self) -> u8 {
                    self.core.data.level
                }
                #[wasm_bindgen(getter = mode)]
                pub fn get_mode(&self) -> u16 {
                    self.core.data.mode
                }
                #[wasm_bindgen(getter = is_completed)]
                pub fn get_is_completed(&self) -> bool {
                    self.core.data.is_completed
                }
                #[wasm_bindgen(getter = is_official)]
                pub fn get_is_official(&self) -> bool {
                    self.core.data.is_official
                }
                #[wasm_bindgen(getter = is_fair)]
                pub fn get_is_fair(&self) -> bool {
                    self.core.data.is_fair
                }
                #[wasm_bindgen(getter = mine_num)]
                pub fn get_mine_num(&self) -> usize {
                    self.core.data.mine_num
                }
                #[wasm_bindgen(getter = player_identifier)]
                pub fn get_player_identifier(&self) -> String {
                    self.core.data.player_identifier.clone()
                }
                #[wasm_bindgen(getter = race_identifier)]
                pub fn get_race_identifier(&self) -> String {
                    self.core.data.race_identifier.clone()
                }
                #[wasm_bindgen(getter = unique_identifier)]
                pub fn get_unique_identifier(&self) -> String {
                    self.core.data.unique_identifier.clone()
                }
                #[wasm_bindgen(getter = country)]
                pub fn get_country(&self) -> String {
                    self.core.data.country.clone()
                }
                #[wasm_bindgen(getter = device_uuid)]
                pub fn get_device_uuid(&self) -> Vec<u8> {
                    self.core.data.device_uuid.clone()
                }
                #[wasm_bindgen(getter = bbbv)]
                pub fn get_bbbv(&self) -> usize {
                    self.core.data.static_params.bbbv
                }
                #[wasm_bindgen(getter = start_time)]
                pub fn get_start_time(&self) -> u64 {
                    self.core.data.start_time
                }
                #[wasm_bindgen(getter = end_time)]
                pub fn get_end_time(&self) -> u64 {
                    self.core.data.end_time
                }
                #[wasm_bindgen(getter = op)]
                pub fn get_op(&self) -> usize {
                    self.core.data.static_params.op
                }
                #[wasm_bindgen(getter = isl)]
                pub fn get_isl(&self) -> usize {
                    self.core.data.static_params.isl
                }
                #[wasm_bindgen(getter = zini)]
                pub fn get_zini(&self) -> usize {
                    self.core.data.static_params.zini
                }
                #[wasm_bindgen(getter = hzini)]
                pub fn get_hzini(&self) -> usize {
                    self.core.data.static_params.hzini
                }
                #[wasm_bindgen(getter = cell0)]
                pub fn get_cell0(&self) -> usize {
                    self.core.data.static_params.cell0
                }
                #[wasm_bindgen(getter = cell1)]
                pub fn get_cell1(&self) -> usize {
                    self.core.data.static_params.cell1
                }
                #[wasm_bindgen(getter = cell2)]
                pub fn get_cell2(&self) -> usize {
                    self.core.data.static_params.cell2
                }
                #[wasm_bindgen(getter = cell3)]
                pub fn get_cell3(&self) -> usize {
                    self.core.data.static_params.cell3
                }
                #[wasm_bindgen(getter = cell4)]
                pub fn get_cell4(&self) -> usize {
                    self.core.data.static_params.cell4
                }
                #[wasm_bindgen(getter = cell5)]
                pub fn get_cell5(&self) -> usize {
                    self.core.data.static_params.cell5
                }
                #[wasm_bindgen(getter = cell6)]
                pub fn get_cell6(&self) -> usize {
                    self.core.data.static_params.cell6
                }
                #[wasm_bindgen(getter = cell7)]
                pub fn get_cell7(&self) -> usize {
                    self.core.data.static_params.cell7
                }
                #[wasm_bindgen(getter = cell8)]
                pub fn get_cell8(&self) -> usize {
                    self.core.data.static_params.cell8
                }
                #[wasm_bindgen(getter = rtime)]
                pub fn get_rtime(&self) -> f64 {
                    self.core.data.get_rtime().unwrap()
                }
                #[wasm_bindgen(getter = rtime_ms)]
                pub fn get_rtime_ms(&self) -> u32 {
                    self.core.data.get_rtime_ms().unwrap()
                }
                #[wasm_bindgen(getter = etime)]
                pub fn get_etime(&self) -> f64 {
                    self.core.data.get_etime().unwrap()
                }
                #[wasm_bindgen(getter = video_start_time)]
                pub fn get_video_start_time(&self) -> f64 {
                    self.core.data.get_video_start_time().unwrap()
                }
                #[wasm_bindgen(getter = video_end_time)]
                pub fn get_video_end_time(&self) -> f64 {
                    self.core.data.get_video_end_time().unwrap()
                }
                #[wasm_bindgen(getter = bbbv_s)]
                pub fn get_bbbv_s(&self) -> f64 {
                    self.core.data.get_bbbv_s().unwrap()
                }
                #[wasm_bindgen(getter = stnb)]
                pub fn get_stnb(&self) -> f64 {
                    self.core.data.get_stnb().unwrap()
                }
                #[wasm_bindgen(getter = rqp)]
                pub fn get_rqp(&self) -> f64 {
                    self.core.data.get_rqp().unwrap()
                }
                #[wasm_bindgen(getter = left)]
                pub fn get_left(&self) -> usize {
                    self.core.data.get_left()
                }
                #[wasm_bindgen(getter = right)]
                pub fn get_right(&self) -> usize {
                    self.core.data.get_right()
                }
                #[wasm_bindgen(getter = double)]
                pub fn get_double(&self) -> usize {
                    self.core.data.get_double()
                }
                #[wasm_bindgen(getter = cl)]
                pub fn get_cl(&self) -> usize {
                    self.core.data.get_cl()
                }
                #[wasm_bindgen(getter = flag)]
                pub fn get_flag(&self) -> usize {
                    self.core.data.get_flag()
                }
                /// 是否盲扫（没有标过雷）。`undefined` 表示未知，与 Python 端的 `nf` 一致。
                #[wasm_bindgen(getter = nf)]
                pub fn get_nf(&self) -> Option<bool> {
                    self.core.data.nf
                }
                #[wasm_bindgen(getter = bbbv_solved)]
                pub fn get_bbbv_solved(&self) -> usize {
                    self.core.data.get_bbbv_solved().unwrap()
                }
                #[wasm_bindgen(getter = bbbv_solved_left)]
                pub fn get_bbbv_solved_left(&self) -> usize {
                    self.core.data.get_bbbv_solved_left().unwrap()
                }
                #[wasm_bindgen(getter = bbbv_solved_chord)]
                pub fn get_bbbv_solved_chord(&self) -> usize {
                    self.core.data.get_bbbv_solved_chord().unwrap()
                }
                #[wasm_bindgen(getter = lce)]
                pub fn get_lce(&self) -> usize {
                    self.core.data.get_lce().unwrap()
                }
                #[wasm_bindgen(getter = rce)]
                pub fn get_rce(&self) -> usize {
                    self.core.data.get_rce().unwrap()
                }
                #[wasm_bindgen(getter = dce)]
                pub fn get_dce(&self) -> usize {
                    self.core.data.get_dce().unwrap()
                }
                #[wasm_bindgen(getter = ce)]
                pub fn get_ce(&self) -> usize {
                    self.core.data.get_ce().unwrap()
                }
                #[wasm_bindgen(getter = left_s)]
                pub fn get_left_s(&self) -> f64 {
                    self.core.data.get_left_s()
                }
                #[wasm_bindgen(getter = right_s)]
                pub fn get_right_s(&self) -> f64 {
                    self.core.data.get_right_s()
                }
                #[wasm_bindgen(getter = double_s)]
                pub fn get_double_s(&self) -> f64 {
                    self.core.data.get_double_s()
                }
                #[wasm_bindgen(getter = cl_s)]
                pub fn get_cl_s(&self) -> f64 {
                    self.core.data.get_cl_s()
                }
                #[wasm_bindgen(getter = flag_s)]
                pub fn get_flag_s(&self) -> f64 {
                    self.core.data.get_flag_s()
                }
                #[wasm_bindgen(getter = path)]
                pub fn get_path(&self) -> f64 {
                    self.core.data.get_path()
                }
                #[wasm_bindgen(getter = c_path)]
                pub fn get_c_path(&self) -> f64 {
                    self.core.data.get_c_path()
                }
                #[wasm_bindgen(getter = e_path)]
                pub fn get_e_path(&self) -> f64 {
                    self.core.data.get_e_path()
                }
                #[wasm_bindgen(getter = ce_s)]
                pub fn get_ce_s(&self) -> f64 {
                    self.core.data.get_ce_s().unwrap()
                }
                #[wasm_bindgen(getter = ioe)]
                pub fn get_ioe(&self) -> f64 {
                    self.core.data.get_ioe().unwrap()
                }
                #[wasm_bindgen(getter = thrp)]
                pub fn get_thrp(&self) -> f64 {
                    self.core.data.get_thrp().unwrap()
                }
                #[wasm_bindgen(getter = corr)]
                pub fn get_corr(&self) -> f64 {
                    self.core.data.get_corr().unwrap()
                }
                #[wasm_bindgen(getter = events)]
                pub fn get_events(&self) -> JsValue {
                    let array = Array::new();
                    for i in self.core.data.video_action_state_recorder.clone(){
                        let v = VideoActionStateRecorder{core: i};
                        array.push(&JsValue::from(v));
                    }
                    array.into()
                }
                /// 列式返回不含 mv 的鼠标按键事件：time、mouse、x、y、useful_level、mouse_state。
                pub fn click_events(&self) -> JsValue {
                    collect_mouse_events(&self.core.data, false)
                }
                /// 列式返回全部 Event::Mouse（含 mv 与 l/r/m 半事件）：time、mouse、x、y、useful_level、mouse_state。
                pub fn mouse_events(&self) -> JsValue {
                    collect_mouse_events(&self.core.data, true)
                }
                /// 与 click_events() 严格对齐：每条点击执行前、执行后的局面在 game_board_stream 中的下标。
                pub fn click_board_mapping(&self) -> JsValue {
                    collect_click_board_mapping(&self.core.data)
                }
                #[wasm_bindgen(getter = game_board_stream)]
                pub fn get_game_board_stream(&self) -> JsValue {
                    collect_game_board_stream(&self.core.data)
                }
                #[wasm_bindgen(getter = current_event_id)]
                pub fn get_current_event_id(&self) -> usize {
                    self.core.data.current_event_id
                }
                #[wasm_bindgen(setter = current_event_id)]
                pub fn set_current_event_id(&mut self, id: usize) {
                    self.core.data.current_event_id = id
                }
                #[wasm_bindgen(getter = board)]
                pub fn get_board(&self) -> JsValue {
                    vec_vec_to_js_value(self.core.data.board.clone())
                }
                #[wasm_bindgen(getter = game_board)]
                pub fn get_game_board(&self) -> JsValue {
                    vec_vec_to_js_value(self.core.data.get_game_board().clone())
                }
                #[wasm_bindgen(getter = game_board_poss)]
                pub fn get_game_board_poss(&mut self) -> JsValue {
                    vec_vec_to_js_value(self.core.data.get_game_board_poss().clone())
                }
                #[wasm_bindgen(getter = mouse_state)]
                pub fn get_mouse_state(&self) -> u32 {
                    match self.core.data.video_action_state_recorder[self.core.data.current_event_id]
                        .mouse_state
                    {
                        ms::MouseState::UpUp => 1,
                        ms::MouseState::UpDown => 2,
                        ms::MouseState::UpDownNotFlag => 3,
                        ms::MouseState::DownUp => 4,
                        ms::MouseState::Chording => 5,
                        ms::MouseState::ChordingNotFlag => 6,
                        ms::MouseState::DownUpAfterChording => 7,
                        ms::MouseState::Undefined => 8,
                    }
                }
                /// 局面状态
                #[wasm_bindgen(getter = game_board_state)]
                pub fn get_game_board_state(&self) -> usize {
                    match self.core.data.game_board_state {
                        ms::GameBoardState::Ready => 1,
                        ms::GameBoardState::Playing => 2,
                        ms::GameBoardState::Win => 3,
                        ms::GameBoardState::Loss => 4,
                        ms::GameBoardState::PreFlaging => 5,
                        ms::GameBoardState::Display => 6,
                    }
                }
                /// 返回当前光标的位置，播放录像用
                #[wasm_bindgen(getter = x_y)]
                pub fn get_x_y(&self) -> CursorPos {
                    let (x, y) = self.core.data.get_x_y().unwrap();
                    CursorPos{x, y}
                }
                #[wasm_bindgen(getter = checksum)]
                pub fn get_checksum(&self) -> Vec<u8> {
                    self.core.data.get_checksum().unwrap().to_vec()
                }
                #[wasm_bindgen(getter = pix_size)]
                pub fn get_pix_size(&self) -> u8 {
                    self.core.data.get_pix_size().unwrap()
                }
                #[wasm_bindgen(setter = current_time)]
                pub fn set_current_time(&mut self, time: f64) {
                    self.core.data.set_current_time(time);
                }
                pub fn is_valid(&self) -> u8 {
                    self.core.data.is_valid()
                }
                /// `is_valid()` 的原因明细版本：返回 ValidityReport 对象，
                /// 含 verdict（与 `is_valid()` 恒一致）、首要原因与全部命中原因。
                pub fn is_valid_report(&self) -> ValidityReport {
                    ValidityReport::from_core(self.core.data.is_valid_report())
                }
            }
        )*

    };
}
generate_video!(AvfVideo, EvfVideo, MvfVideo, RmvVideo);

#[wasm_bindgen]
pub struct BaseVideo {
    core: ms::BaseVideo<Vec<Vec<i32>>>,
}

#[wasm_bindgen]
impl BaseVideo {
    #[wasm_bindgen(constructor)]
    pub fn new(board: JsValue, cell_pixel_size: u8) -> BaseVideo {
        let board_vec = js_value_to_vec_vec(board);
        let mut core = ms::BaseVideo::<Vec<Vec<i32>>>::new(board_vec, cell_pixel_size);
        // 与 Python 端一致：开局还没标过旗，按盲扫开始。
        // 底层 BaseVideo<Vec<Vec<i32>>> 默认 nf 为 None，这里取状态机的初值。
        core.nf = Some(core.minesweeper_board.nf);
        BaseVideo { core }
    }
    pub fn step(&mut self, e: &str, x: usize, y: usize) {
        self.core.step(e, (x, y)).unwrap();
    }
    pub fn step_game_state(&mut self, e: &str) {
        self.core.step_game_state(e).unwrap();
    }
    pub fn set_board(&mut self, board: JsValue) {
        let board_vec = js_value_to_vec_vec(board);
        self.core.set_board(board_vec).unwrap();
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
    pub fn is_valid(&self) -> u8 {
        self.core.is_valid()
    }
    /// `is_valid()` 的原因明细版本：返回 ValidityReport 对象。
    pub fn is_valid_report(&self) -> ValidityReport {
        ValidityReport::from_core(self.core.is_valid_report())
    }
    // ---------- getters ----------
    #[wasm_bindgen(getter = raw_data)]
    pub fn get_raw_data(&self) -> Vec<u8> {
        self.core.get_raw_data().unwrap()
    }
    #[wasm_bindgen(getter = time)]
    pub fn get_time(&self) -> f64 {
        self.core.get_time()
    }
    #[wasm_bindgen(getter = software)]
    pub fn get_software(&self) -> String {
        self.core.software.clone()
    }
    #[wasm_bindgen(getter = row)]
    pub fn get_row(&self) -> usize {
        self.core.height
    }
    #[wasm_bindgen(getter = column)]
    pub fn get_column(&self) -> usize {
        self.core.width
    }
    #[wasm_bindgen(getter = level)]
    pub fn get_level(&self) -> u8 {
        self.core.level
    }
    #[wasm_bindgen(getter = mode)]
    pub fn get_mode(&self) -> u16 {
        self.core.mode
    }
    #[wasm_bindgen(getter = is_completed)]
    pub fn get_is_completed(&self) -> bool {
        self.core.is_completed
    }
    #[wasm_bindgen(getter = is_official)]
    pub fn get_is_official(&self) -> bool {
        self.core.is_official
    }
    #[wasm_bindgen(getter = is_fair)]
    pub fn get_is_fair(&self) -> bool {
        self.core.is_fair
    }
    #[wasm_bindgen(getter = mine_num)]
    pub fn get_mine_num(&self) -> usize {
        self.core.mine_num
    }
    #[wasm_bindgen(getter = player_identifier)]
    pub fn get_player_identifier(&self) -> String {
        self.core.player_identifier.clone()
    }
    #[wasm_bindgen(getter = race_identifier)]
    pub fn get_race_identifier(&self) -> String {
        self.core.race_identifier.clone()
    }
    #[wasm_bindgen(getter = unique_identifier)]
    pub fn get_unique_identifier(&self) -> String {
        self.core.unique_identifier.clone()
    }
    #[wasm_bindgen(getter = country)]
    pub fn get_country(&self) -> String {
        self.core.country.clone()
    }
    #[wasm_bindgen(getter = bbbv)]
    pub fn get_bbbv(&self) -> usize {
        self.core.static_params.bbbv
    }
    #[wasm_bindgen(getter = zini)]
    pub fn get_zini(&self) -> usize {
        self.core.static_params.zini
    }
    #[wasm_bindgen(getter = hzini)]
    pub fn get_hzini(&self) -> usize {
        self.core.static_params.hzini
    }
    #[wasm_bindgen(getter = start_time)]
    pub fn get_start_time(&self) -> u64 {
        self.core.start_time
    }
    #[wasm_bindgen(getter = end_time)]
    pub fn get_end_time(&self) -> u64 {
        self.core.end_time
    }
    #[wasm_bindgen(getter = op)]
    pub fn get_op(&self) -> usize {
        self.core.static_params.op
    }
    #[wasm_bindgen(getter = isl)]
    pub fn get_isl(&self) -> usize {
        self.core.static_params.isl
    }
    #[wasm_bindgen(getter = cell0)]
    pub fn get_cell0(&self) -> usize {
        self.core.static_params.cell0
    }
    #[wasm_bindgen(getter = cell1)]
    pub fn get_cell1(&self) -> usize {
        self.core.static_params.cell1
    }
    #[wasm_bindgen(getter = cell2)]
    pub fn get_cell2(&self) -> usize {
        self.core.static_params.cell2
    }
    #[wasm_bindgen(getter = cell3)]
    pub fn get_cell3(&self) -> usize {
        self.core.static_params.cell3
    }
    #[wasm_bindgen(getter = cell4)]
    pub fn get_cell4(&self) -> usize {
        self.core.static_params.cell4
    }
    #[wasm_bindgen(getter = cell5)]
    pub fn get_cell5(&self) -> usize {
        self.core.static_params.cell5
    }
    #[wasm_bindgen(getter = cell6)]
    pub fn get_cell6(&self) -> usize {
        self.core.static_params.cell6
    }
    #[wasm_bindgen(getter = cell7)]
    pub fn get_cell7(&self) -> usize {
        self.core.static_params.cell7
    }
    #[wasm_bindgen(getter = cell8)]
    pub fn get_cell8(&self) -> usize {
        self.core.static_params.cell8
    }
    #[wasm_bindgen(getter = rtime)]
    pub fn get_rtime(&self) -> f64 {
        self.core.get_rtime().unwrap()
    }
    #[wasm_bindgen(getter = rtime_ms)]
    pub fn get_rtime_ms(&self) -> u32 {
        self.core.get_rtime_ms().unwrap()
    }
    #[wasm_bindgen(getter = etime)]
    pub fn get_etime(&self) -> f64 {
        self.core.get_etime().unwrap()
    }
    #[wasm_bindgen(getter = video_start_time)]
    pub fn get_video_start_time(&self) -> f64 {
        self.core.get_video_start_time().unwrap()
    }
    #[wasm_bindgen(getter = video_end_time)]
    pub fn get_video_end_time(&self) -> f64 {
        self.core.get_video_end_time().unwrap()
    }
    #[wasm_bindgen(getter = bbbv_s)]
    pub fn get_bbbv_s(&self) -> f64 {
        self.core.get_bbbv_s().unwrap()
    }
    #[wasm_bindgen(getter = stnb)]
    pub fn get_stnb(&self) -> f64 {
        self.core.get_stnb().unwrap()
    }
    #[wasm_bindgen(getter = rqp)]
    pub fn get_rqp(&self) -> f64 {
        self.core.get_rqp().unwrap()
    }
    #[wasm_bindgen(getter = qg)]
    pub fn get_qg(&self) -> f64 {
        self.core.get_qg().unwrap()
    }
    #[wasm_bindgen(getter = left)]
    pub fn get_left(&self) -> usize {
        self.core.get_left()
    }
    #[wasm_bindgen(getter = right)]
    pub fn get_right(&self) -> usize {
        self.core.get_right()
    }
    #[wasm_bindgen(getter = double)]
    pub fn get_double(&self) -> usize {
        self.core.get_double()
    }
    #[wasm_bindgen(getter = cl)]
    pub fn get_cl(&self) -> usize {
        self.core.get_cl()
    }
    #[wasm_bindgen(getter = flag)]
    pub fn get_flag(&self) -> usize {
        self.core.get_flag()
    }
    /// 是否盲扫（没有标过雷）。`undefined` 表示未知，与 Python 端的 `nf` 一致。
    #[wasm_bindgen(getter = nf)]
    pub fn get_nf(&self) -> Option<bool> {
        self.core.nf
    }
    #[wasm_bindgen(getter = bbbv_solved)]
    pub fn get_bbbv_solved(&self) -> usize {
        self.core.get_bbbv_solved().unwrap()
    }
    #[wasm_bindgen(getter = bbbv_solved_left)]
    pub fn get_bbbv_solved_left(&self) -> usize {
        self.core.get_bbbv_solved_left().unwrap()
    }
    #[wasm_bindgen(getter = bbbv_solved_chord)]
    pub fn get_bbbv_solved_chord(&self) -> usize {
        self.core.get_bbbv_solved_chord().unwrap()
    }
    #[wasm_bindgen(getter = lce)]
    pub fn get_lce(&self) -> usize {
        self.core.get_lce().unwrap()
    }
    #[wasm_bindgen(getter = rce)]
    pub fn get_rce(&self) -> usize {
        self.core.get_rce().unwrap()
    }
    #[wasm_bindgen(getter = dce)]
    pub fn get_dce(&self) -> usize {
        self.core.get_dce().unwrap()
    }
    #[wasm_bindgen(getter = ce)]
    pub fn get_ce(&self) -> usize {
        self.core.get_ce().unwrap()
    }
    #[wasm_bindgen(getter = left_s)]
    pub fn get_left_s(&self) -> f64 {
        self.core.get_left_s()
    }
    #[wasm_bindgen(getter = right_s)]
    pub fn get_right_s(&self) -> f64 {
        self.core.get_right_s()
    }
    #[wasm_bindgen(getter = double_s)]
    pub fn get_double_s(&self) -> f64 {
        self.core.get_double_s()
    }
    #[wasm_bindgen(getter = cl_s)]
    pub fn get_cl_s(&self) -> f64 {
        self.core.get_cl_s()
    }
    #[wasm_bindgen(getter = flag_s)]
    pub fn get_flag_s(&self) -> f64 {
        self.core.get_flag_s()
    }
    #[wasm_bindgen(getter = path)]
    pub fn get_path(&self) -> f64 {
        self.core.get_path()
    }
    #[wasm_bindgen(getter = c_path)]
    pub fn get_c_path(&self) -> f64 {
        self.core.get_c_path()
    }
    #[wasm_bindgen(getter = e_path)]
    pub fn get_e_path(&self) -> f64 {
        self.core.get_e_path()
    }
    #[wasm_bindgen(getter = ce_s)]
    pub fn get_ce_s(&self) -> f64 {
        self.core.get_ce_s().unwrap()
    }
    #[wasm_bindgen(getter = ioe)]
    pub fn get_ioe(&self) -> f64 {
        self.core.get_ioe().unwrap()
    }
    #[wasm_bindgen(getter = thrp)]
    pub fn get_thrp(&self) -> f64 {
        self.core.get_thrp().unwrap()
    }
    #[wasm_bindgen(getter = corr)]
    pub fn get_corr(&self) -> f64 {
        self.core.get_corr().unwrap()
    }
    #[wasm_bindgen(getter = pluck)]
    pub fn get_pluck(&mut self) -> f64 {
        self.core.get_pluck().unwrap()
    }
    #[wasm_bindgen(getter = luck)]
    pub fn get_luck(&mut self) -> f64 {
        self.core.get_luck().unwrap()
    }
    #[wasm_bindgen(getter = expected_bbbv_solved_per_attempt)]
    pub fn get_expected_bbbv_solved_per_attempt(&mut self) -> f64 {
        self.core.get_expected_bbbv_solved_per_attempt().unwrap()
    }
    #[wasm_bindgen(getter = expected_bbbv_solved_per_win)]
    pub fn get_expected_bbbv_solved_per_win(&mut self) -> f64 {
        self.core.get_expected_bbbv_solved_per_win().unwrap()
    }
    #[wasm_bindgen(getter = expected_time_per_attempt)]
    pub fn get_expected_time_per_attempt(&mut self) -> f64 {
        self.core.get_expected_time_per_attempt().unwrap()
    }
    #[wasm_bindgen(getter = expected_time_per_win)]
    pub fn get_expected_time_per_win(&mut self) -> f64 {
        self.core.get_expected_time_per_win().unwrap()
    }
    #[wasm_bindgen(getter = events)]
    pub fn get_events(&self) -> JsValue {
        let array = Array::new();
        for i in &self.core.video_action_state_recorder {
            let v = VideoActionStateRecorder { core: i.clone() };
            array.push(&JsValue::from(v));
        }
        array.into()
    }
    /// 列式返回不含 mv 的鼠标按键事件：time、mouse、x、y、useful_level、mouse_state。
    pub fn click_events(&self) -> JsValue {
        collect_mouse_events(&self.core, false)
    }
    /// 列式返回全部 Event::Mouse（含 mv 与 l/r/m 半事件）：time、mouse、x、y、useful_level、mouse_state。
    pub fn mouse_events(&self) -> JsValue {
        collect_mouse_events(&self.core, true)
    }
    /// 与 click_events() 严格对齐：每条点击执行前、执行后的局面在 game_board_stream 中的下标。
    pub fn click_board_mapping(&self) -> JsValue {
        collect_click_board_mapping(&self.core)
    }
    #[wasm_bindgen(getter = game_board_stream)]
    pub fn get_game_board_stream(&self) -> JsValue {
        collect_game_board_stream(&self.core)
    }
    #[wasm_bindgen(getter = current_event_id)]
    pub fn get_current_event_id(&self) -> usize {
        self.core.current_event_id
    }
    #[wasm_bindgen(getter = game_board)]
    pub fn get_game_board(&self) -> JsValue {
        vec_vec_to_js_value(self.core.get_game_board())
    }
    #[wasm_bindgen(getter = game_board_poss)]
    pub fn get_game_board_poss(&mut self) -> JsValue {
        vec_vec_to_js_value(self.core.get_game_board_poss())
    }
    #[wasm_bindgen(getter = board)]
    pub fn get_board(&self) -> JsValue {
        vec_vec_to_js_value(self.core.board.clone())
    }
    #[wasm_bindgen(getter = mouse_state)]
    pub fn get_mouse_state(&self) -> u32 {
        self.core.get_mouse_state() as u32
    }
    #[wasm_bindgen(getter = game_board_state)]
    pub fn get_game_board_state(&self) -> usize {
        match self.core.game_board_state {
            ms::GameBoardState::Ready => 1,
            ms::GameBoardState::Playing => 2,
            ms::GameBoardState::Win => 3,
            ms::GameBoardState::Loss => 4,
            ms::GameBoardState::PreFlaging => 5,
            ms::GameBoardState::Display => 6,
        }
    }
    #[wasm_bindgen(getter = x_y)]
    pub fn get_x_y(&self) -> CursorPos {
        let (x, y) = self.core.get_x_y().unwrap();
        CursorPos { x, y }
    }
    #[wasm_bindgen(getter = checksum)]
    pub fn get_checksum(&self) -> Vec<u8> {
        self.core.get_checksum().unwrap()
    }
    #[wasm_bindgen(getter = pix_size)]
    pub fn get_pix_size(&self) -> u8 {
        self.core.get_pix_size().unwrap()
    }
    // ---------- setters ----------
    #[wasm_bindgen(setter = current_event_id)]
    pub fn set_current_event_id(&mut self, id: usize) {
        let _ = self.core.set_current_event_id(id);
    }
    #[wasm_bindgen(setter = current_time)]
    pub fn set_current_time(&mut self, time: f64) {
        self.core.set_current_time(time);
    }
    #[wasm_bindgen(setter = software)]
    pub fn set_software(&mut self, software: String) {
        let _ = self.core.set_software(software);
    }
    #[wasm_bindgen(setter = player_identifier)]
    pub fn set_player_identifier(&mut self, player_identifier: String) {
        let _ = self.core.set_player_identifier(player_identifier);
    }
    #[wasm_bindgen(setter = race_identifier)]
    pub fn set_race_identifier(&mut self, race_identifier: String) {
        let _ = self.core.set_race_identifier(race_identifier);
    }
    #[wasm_bindgen(setter = unique_identifier)]
    pub fn set_unique_identifier(&mut self, unique_identifier: String) {
        let _ = self.core.set_unique_identifier(unique_identifier);
    }
    #[wasm_bindgen(setter = country)]
    pub fn set_country(&mut self, country: String) {
        let _ = self.core.set_country(country);
    }
    #[wasm_bindgen(setter = device_uuid)]
    pub fn set_device_uuid(&mut self, device_uuid: Vec<u8>) {
        let _ = self.core.set_device_uuid(device_uuid);
    }
    #[wasm_bindgen(setter = checksum)]
    pub fn set_checksum(&mut self, checksum: Vec<u8>) {
        let _ = self.core.set_checksum(checksum);
    }
    #[wasm_bindgen(setter = pix_size)]
    pub fn set_pix_size(&mut self, pix_size: u8) {
        let _ = self.core.set_pix_size(pix_size);
    }
    #[wasm_bindgen(setter = video_playing_pix_size)]
    pub fn set_video_playing_pix_size(&mut self, pix_size: u8) {
        self.core.set_video_playing_pix_size(pix_size);
    }
    #[wasm_bindgen(setter = use_question)]
    pub fn set_use_question(&mut self, use_question: bool) {
        let _ = self.core.set_use_question(use_question);
    }
    #[wasm_bindgen(setter = use_cursor_pos_lim)]
    pub fn set_use_cursor_pos_lim(&mut self, use_cursor_pos_lim: bool) {
        let _ = self.core.set_use_cursor_pos_lim(use_cursor_pos_lim);
    }
    #[wasm_bindgen(setter = use_auto_replay)]
    pub fn set_use_auto_replay(&mut self, use_auto_replay: bool) {
        let _ = self.core.set_use_auto_replay(use_auto_replay);
    }
    #[wasm_bindgen(setter = is_official)]
    pub fn set_is_official(&mut self, is_official: bool) {
        let _ = self.core.set_is_official(is_official);
    }
    #[wasm_bindgen(setter = is_fair)]
    pub fn set_is_fair(&mut self, is_fair: bool) {
        let _ = self.core.set_is_fair(is_fair);
    }
    #[wasm_bindgen(setter = mode)]
    pub fn set_mode(&mut self, mode: u16) {
        let _ = self.core.set_mode(mode);
    }
}








