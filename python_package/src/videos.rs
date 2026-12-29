use crate::base_video::{
    collect_click_board_mapping, collect_game_board_stream, collect_mouse_events,
};
use crate::{PyGameBoard, PyVideoActionStateRecorder};
use ms_toollib_original;
use ms_toollib_original::videos::base_video::{ValidityReport};
use ms_toollib_original::videos::{NewSomeVideo, NewSomeVideo2};
use ms_toollib_original::{GameBoardState, MouseState};
use pyo3::prelude::*;

/// 录像审核的详细判定结果，由各录像类的 `is_valid_report()` 返回。
/// - `get_verdict()`：结论整数码，与 `is_valid()` 的返回值恒一致（0=通过、1=不通过、3=可疑）。
/// - `get_reason()` / `get_reason_code()`：首要原因（按 `is_valid()` 原短路顺序的第一个命中）。
/// - `get_details()`：全部命中原因的名称列表，按检查顺序排列，供人工复核。
#[pyclass(name = "ValidityReport", unsendable)]
pub struct PyValidityReport {
    pub core: ValidityReport,
}

#[pymethods]
impl PyValidityReport {
    /// 结论整数码：0=通过、1=不通过、3=可疑（需人工复核）。与 `is_valid()` 恒一致。
    #[getter]
    pub fn get_verdict(&self) -> u8 {
        self.core.verdict.as_u8()
    }
    /// 首要原因的名称；全部通过时为 None。
    #[getter]
    pub fn get_reason(&self) -> Option<String> {
        self.core.reason.as_ref().map(|r| r.name().to_string())
    }
    /// 首要原因的整数码；全部通过时为 None。
    #[getter]
    pub fn get_reason_code(&self) -> Option<u8> {
        self.core.reason.as_ref().map(|r| r.code())
    }
    /// 全部命中原因的名称列表，按检查顺序（优先级）排列。
    #[getter]
    pub fn get_details(&self) -> Vec<String> {
        self.core
            .details
            .iter()
            .map(|r| r.name().to_string())
            .collect()
    }
    fn __repr__(&self) -> String {
        let reason = match &self.core.reason {
            Some(r) => r.name().to_string(),
            None => "None".to_string(),
        };
        let details = self
            .core
            .details
            .iter()
            .map(|r| r.name().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "ValidityReport(verdict={}, reason={}, details=[{}])",
            self.core.verdict.as_u8(),
            reason,
            details
        )
    }
}

// 定义宏，生成所有类型录像的子类
macro_rules! generate_video {
    ($name:ident) => {
        #[pyclass(subclass, unsendable)]
        pub struct $name {
            pub core: ms_toollib_original::$name,
        }

        #[pymethods]
        impl $name {
            #[new]
            #[pyo3(signature = (file_name="", raw_data=vec![]))]
            pub fn new(file_name: &str, raw_data: Vec<u8>) -> $name {
                if raw_data.is_empty() {
                    let c = <ms_toollib_original::$name as NewSomeVideo<&str>>::new(file_name);
                    return $name { core: c };
                } else {
                    let c = <ms_toollib_original::$name as NewSomeVideo2<Vec<u8>, &str>>::new(
                        raw_data, file_name,
                    );
                    return $name { core: c };
                }
            }
            pub fn parse(&mut self) -> PyResult<()> {
                self.core.parse().map_err(|e| {
                    pyo3::exceptions::PyValueError::new_err(format!("录像解析失败：{e}"))
                })
            }
            pub fn analyse(&mut self) {
                self.core.data.analyse();
            }
            pub fn analyse_for_features(&mut self, controller: Vec<String>) {
                let controller_slice: &Vec<&str> =
                    &controller.iter().map(|s| s.as_str()).collect::<Vec<_>>();
                self.core.data.analyse_for_features(controller_slice);
            }
            pub fn generate_evf_v0_raw_data(&mut self) {
                self.core.data.generate_evf_v0_raw_data();
            }
            pub fn generate_evf_v2_raw_data(&mut self) {
                self.core.data.generate_evf_v2_raw_data();
            }
            pub fn generate_evf_v3_raw_data(&mut self) {
                self.core.data.generate_evf_v3_raw_data();
            }
            pub fn generate_evf_v4_raw_data(&mut self) {
                self.core.data.generate_evf_v4_raw_data();
            }
            pub fn save_to_evf_file(&self, file_name: &str) -> PyResult<String> {
                let output_file_name = self.core.data.save_to_evf_file(file_name);
                Ok(output_file_name)
            }
            #[getter]
            fn get_file_name(&self) -> PyResult<String> {
                Ok(self.core.file_name.clone())
            }
            #[getter]
            fn get_raw_data(&self) -> PyResult<Vec<u8>> {
                Ok(self.core.data.get_raw_data().unwrap())
            }
            #[getter]
            fn get_board(&self) -> PyResult<Vec<Vec<i32>>> {
                Ok(self.core.data.board.clone())
            }
            #[getter]
            fn get_time(&self) -> PyResult<f64> {
                Ok(self.core.data.get_time())
            }
            #[getter]
            fn get_software(&self) -> PyResult<String> {
                Ok(self.core.data.software.clone())
            }
            #[getter]
            fn get_row(&self) -> PyResult<usize> {
                Ok(self.core.data.height)
            }
            #[getter]
            fn get_column(&self) -> PyResult<usize> {
                Ok(self.core.data.width)
            }
            #[getter]
            fn get_level(&self) -> PyResult<u8> {
                Ok(self.core.data.level)
            }
            #[getter]
            fn get_mode(&self) -> PyResult<u16> {
                Ok(self.core.data.mode)
            }
            #[getter]
            fn get_is_completed(&self) -> PyResult<bool> {
                Ok(self.core.data.is_completed)
            }
            #[getter]
            fn get_is_official(&self) -> PyResult<bool> {
                Ok(self.core.data.is_official)
            }
            #[getter]
            fn get_is_fair(&self) -> PyResult<bool> {
                Ok(self.core.data.is_fair)
            }
            #[getter]
            fn get_mine_num(&self) -> PyResult<usize> {
                Ok(self.core.data.mine_num)
            }
            #[getter]
            fn get_player_identifier(&self) -> PyResult<String> {
                Ok(self.core.data.player_identifier.clone())
            }
            #[getter]
            fn get_race_identifier(&self) -> PyResult<String> {
                Ok(self.core.data.race_identifier.clone())
            }
            #[getter]
            fn get_unique_identifier(&self) -> PyResult<String> {
                Ok(self.core.data.unique_identifier.clone())
            }
            #[getter]
            fn get_country(&self) -> PyResult<String> {
                Ok(self.core.data.country.clone())
            }
            #[getter]
            fn get_bbbv(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.bbbv)
            }
            #[getter]
            fn get_start_time(&self) -> PyResult<u64> {
                Ok(self.core.data.start_time)
            }
            #[getter]
            fn get_end_time(&self) -> PyResult<u64> {
                Ok(self.core.data.end_time)
            }
            #[getter]
            fn get_op(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.op)
            }
            #[getter]
            fn get_isl(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.isl)
            }
            #[getter]
            fn get_zini(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.zini)
            }
            #[getter]
            fn get_hzini(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.hzini)
            }
            #[getter]
            fn get_cell0(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell0)
            }
            #[getter]
            fn get_cell1(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell1)
            }
            #[getter]
            fn get_cell2(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell2)
            }
            #[getter]
            fn get_cell3(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell3)
            }
            #[getter]
            fn get_cell4(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell4)
            }
            #[getter]
            fn get_cell5(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell5)
            }
            #[getter]
            fn get_cell6(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell6)
            }
            #[getter]
            fn get_cell7(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell7)
            }
            #[getter]
            fn get_cell8(&self) -> PyResult<usize> {
                Ok(self.core.data.static_params.cell8)
            }
            #[getter]
            fn get_rtime(&self) -> PyResult<f64> {
                Ok(self.core.data.get_rtime().unwrap())
            }
            #[getter]
            fn get_rtime_ms(&self) -> PyResult<u32> {
                Ok(self.core.data.get_rtime_ms().unwrap())
            }
            #[getter]
            fn get_etime(&self) -> PyResult<f64> {
                Ok(self.core.data.get_etime().unwrap())
            }
            #[getter]
            pub fn get_video_start_time(&self) -> PyResult<f64> {
                Ok(self.core.data.get_video_start_time().unwrap())
            }
            #[getter]
            pub fn get_video_end_time(&self) -> PyResult<f64> {
                Ok(self.core.data.get_video_end_time().unwrap())
            }
            #[getter]
            fn get_bbbv_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_bbbv_s().unwrap())
            }
            #[getter]
            fn get_stnb(&self) -> PyResult<f64> {
                Ok(self.core.data.get_stnb().unwrap())
            }
            #[getter]
            fn get_rqp(&self) -> PyResult<f64> {
                Ok(self.core.data.get_rqp().unwrap())
            }
            #[getter]
            fn get_qg(&self) -> PyResult<f64> {
                Ok(self.core.data.get_qg().unwrap())
            }
            #[getter]
            fn get_left(&self) -> PyResult<usize> {
                Ok(self.core.data.get_left())
            }
            #[getter]
            fn get_right(&self) -> PyResult<usize> {
                Ok(self.core.data.get_right())
            }
            #[getter]
            fn get_double(&self) -> PyResult<usize> {
                Ok(self.core.data.get_double())
            }
            #[getter]
            fn get_cl(&self) -> PyResult<usize> {
                Ok(self.core.data.get_cl())
            }
            #[getter]
            fn get_flag(&self) -> PyResult<usize> {
                Ok(self.core.data.get_flag())
            }
            #[getter]
            fn get_nf(&self) -> Option<bool> {
                self.core.data.nf
            }
            #[getter]
            fn get_bbbv_solved(&self) -> PyResult<usize> {
                Ok(self.core.data.get_bbbv_solved().unwrap())
            }
            #[getter]
            fn get_bbbv_solved_left(&self) -> PyResult<usize> {
                Ok(self.core.data.get_bbbv_solved_left().unwrap())
            }
            #[getter]
            fn get_bbbv_solved_chord(&self) -> PyResult<usize> {
                Ok(self.core.data.get_bbbv_solved_chord().unwrap())
            }
            #[getter]
            fn get_lce(&self) -> PyResult<usize> {
                Ok(self.core.data.get_lce().unwrap())
            }
            #[getter]
            fn get_rce(&self) -> PyResult<usize> {
                Ok(self.core.data.get_rce().unwrap())
            }
            #[getter]
            fn get_dce(&self) -> PyResult<usize> {
                Ok(self.core.data.get_dce().unwrap())
            }
            #[getter]
            fn get_ce(&self) -> PyResult<usize> {
                Ok(self.core.data.get_ce().unwrap())
            }
            #[getter]
            fn get_left_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_left_s())
            }
            #[getter]
            fn get_right_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_right_s())
            }
            #[getter]
            fn get_double_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_double_s())
            }
            #[getter]
            fn get_cl_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_cl_s())
            }
            #[getter]
            fn get_flag_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_flag_s())
            }
            #[getter]
            fn get_path(&self) -> PyResult<f64> {
                Ok(self.core.data.get_path())
            }
            #[getter]
            fn get_c_path(&self) -> PyResult<f64> {
                Ok(self.core.data.get_c_path())
            }
            #[getter]
            fn get_e_path(&self) -> PyResult<f64> {
                Ok(self.core.data.get_e_path())
            }
            #[getter]
            fn get_ce_s(&self) -> PyResult<f64> {
                Ok(self.core.data.get_ce_s().unwrap())
            }
            #[getter]
            fn get_ioe(&self) -> PyResult<f64> {
                Ok(self.core.data.get_ioe().unwrap())
            }
            #[getter]
            fn get_thrp(&self) -> PyResult<f64> {
                Ok(self.core.data.get_thrp().unwrap())
            }
            #[getter]
            fn get_corr(&self) -> PyResult<f64> {
                Ok(self.core.data.get_corr().unwrap())
            }
            #[getter]
            fn get_pluck(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_pluck().unwrap())
            }
            #[getter]
            fn get_optimal_clicks(&mut self) -> PyResult<usize> {
                self.core.data.get_optimal_clicks().map_err(|_| {
                    pyo3::exceptions::PyRuntimeError::new_err(
                        "optimal clicks is unavailable before the game ends",
                    )
                })
            }
            #[getter]
            fn get_luck(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_luck().unwrap())
            }
            #[getter]
            fn get_expected_bbbv_solved_per_attempt(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_expected_bbbv_solved_per_attempt().unwrap())
            }
            #[getter]
            fn get_expected_bbbv_solved_per_win(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_expected_bbbv_solved_per_win().unwrap())
            }
            #[getter]
            fn get_expected_time_per_attempt(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_expected_time_per_attempt().unwrap())
            }
            #[getter]
            fn get_expected_time_per_win(&mut self) -> PyResult<f64> {
                Ok(self.core.data.get_expected_time_per_win().unwrap())
            }
            #[getter]
            fn get_events(&self) -> PyResult<Vec<PyVideoActionStateRecorder>> {
                Ok(self
                    .core
                    .data
                    .video_action_state_recorder
                    .iter()
                    .map(|x| PyVideoActionStateRecorder { core: x.clone() })
                    .collect())
            }
            /// 列式返回不含 mv 的鼠标按键事件：time、mouse、x、y、useful_level、mouse_state。
            pub fn click_events(
                &self,
            ) -> (Vec<f64>, Vec<String>, Vec<u16>, Vec<u16>, Vec<u8>, Vec<usize>) {
                collect_mouse_events(&self.core.data, false)
            }
            /// 列式返回全部 Event::Mouse（含 mv 与 l/r/m 半事件）：time、mouse、x、y、useful_level、mouse_state。
            pub fn mouse_events(
                &self,
            ) -> (Vec<f64>, Vec<String>, Vec<u16>, Vec<u16>, Vec<u8>, Vec<usize>) {
                collect_mouse_events(&self.core.data, true)
            }
            /// 与 click_events() 严格对齐：每条点击执行前、执行后的局面在 game_board_stream 中的下标。
            pub fn click_board_mapping(&self) -> (Vec<usize>, Vec<usize>) {
                collect_click_board_mapping(&self.core.data)
            }
            #[getter]
            fn get_game_board_stream(&self) -> PyResult<Vec<PyGameBoard>> {
                Ok(collect_game_board_stream(&self.core.data))
            }
            #[getter]
            pub fn get_current_event_id(&self) -> PyResult<usize> {
                Ok(self.core.data.current_event_id)
            }
            #[setter]
            pub fn set_current_event_id(&mut self, id: usize) {
                self.core.data.current_event_id = id
            }
            pub fn draw_all_mines(&mut self) {
                self.core.data.draw_all_mines();
            }
            pub fn flag_all_mines(&mut self) {
                self.core.data.flag_all_mines();
            }
            #[getter]
            pub fn get_game_board(&self) -> PyResult<Vec<Vec<i32>>> {
                Ok(self.core.data.get_game_board())
            }
            #[getter]
            pub fn get_game_board_poss(&mut self) -> PyResult<Vec<Vec<f64>>> {
                Ok(self.core.data.get_game_board_poss())
            }
            #[getter]
            pub fn get_mouse_state(&self) -> PyResult<usize> {
                match self.core.data.video_action_state_recorder[self.core.data.current_event_id]
                    .mouse_state
                {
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
            /// 局面状态（录像播放器的局面状态始终等于6，没有ready、win、fail的概念）
            #[getter]
            pub fn get_game_board_state(&self) -> PyResult<usize> {
                match self.core.data.game_board_state {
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
                Ok(self.core.data.get_x_y().unwrap())
            }
            #[getter]
            pub fn get_checksum(&self) -> PyResult<Vec<u8>> {
                Ok(self.core.data.get_checksum().unwrap())
            }
            #[getter]
            pub fn get_pix_size(&self) -> PyResult<u8> {
                Ok(self.core.data.get_pix_size().unwrap())
            }
            #[setter]
            pub fn set_current_time(&mut self, time: f64) {
                self.core.data.set_current_time(time);
            }
            pub fn is_valid(&self) -> PyResult<u8> {
                Ok(self.core.data.is_valid())
            }
            /// `is_valid()` 的原因明细版本：返回 ValidityReport 对象，
            /// 含 verdict（与 `is_valid()` 恒一致）、首要原因与全部命中原因。
            pub fn is_valid_report(&self) -> PyValidityReport {
                PyValidityReport {
                    core: self.core.data.is_valid_report(),
                }
            }
            #[setter]
            pub fn set_video_playing_pix_size(&mut self, pix_size: u8) {
                self.core.data.set_video_playing_pix_size(pix_size);
            }
            // 读取录像文件后，有可能要转存。此时，例如rmv，录像中的国家信息是用户手动输入的
            // 需要在外部传入。因为所有国家的文本信息有39k，放在工具箱里不合适
            #[setter]
            pub fn set_country(&mut self, country: String) {
                self.core.data.set_country(country).unwrap();
            }
        }
    };
}
generate_video!(AvfVideo);
generate_video!(EvfVideo);
generate_video!(MvfVideo);
generate_video!(RmvVideo);
