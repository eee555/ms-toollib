pub mod types;
pub use types::{
    BoardEvent, ErrReadVideoReason, Event, GameDynamicParams, GameStateEvent, IndexEvent,
    IndexValue, KeyDynamicParams, MouseEvent, VideoActionStateRecorder, VideoAnalyseParams,
    VideoDynamicParams,
};
pub mod avf_video;
pub use avf_video::AvfVideo;
pub mod rmv_video;
pub use rmv_video::RmvVideo;
pub mod evf_video;
pub use evf_video::EvfVideo;
pub mod mvf_video;
pub use mvf_video::MvfVideo;
pub mod base_video;
pub mod software_rules;
pub mod validity_report;
pub mod base_video_audit;
pub use base_video::{
    is_legacy_outside_press_version, is_nf_bit_untrusted_software, software_rule, valid_time_period,
    BaseVideo, SoftwareRule, ValidityReason, ValidityReport, Verdict, SOFTWARE_RULES,
};
pub mod base_video_metrics;
pub mod base_video_generate_evf;
pub mod byte_reader;
pub mod minesweeper_board;
pub mod relayout;
pub use minesweeper_board::{GameBoardState, MinesweeperBoard, MouseState};
mod analyse_methods;
mod pluck;

pub trait NewSomeVideo<T> {
    fn new(file_name: T) -> Self;
}

pub trait NewSomeVideo2<T, U> {
    fn new(raw_data: T, file_name: U) -> Self;
}
