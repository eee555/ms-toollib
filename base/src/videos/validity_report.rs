// 录像审核相关的方法

/// [`BaseVideo::is_valid_report`](BaseVideo::is_valid_report) 的结论级别，
/// 与旧 [`BaseVideo::is_valid`](BaseVideo::is_valid) 的返回值一一对应：
/// [`Verdict::Pass`] = 0、[`Verdict::Fail`] = 1、[`Verdict::Suspect`] = 3。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 通过当前自动检查，未发现已实现规则标记的异常；不代表绝对证明真实。
    Pass,
    /// 不通过：发现明确不符合规则的情况。
    Fail,
    /// 可疑：无法确认或需要人工复核。
    Suspect,
}

impl Verdict {
    /// 与旧 [`BaseVideo::is_valid`](BaseVideo::is_valid) 返回值兼容的整数码：
    /// Pass=0、Fail=1、Suspect=3。
    pub fn as_u8(self) -> u8 {
        match self {
            Verdict::Pass => 0,
            Verdict::Fail => 1,
            Verdict::Suspect => 3,
        }
    }
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict::Pass
    }
}

/// 一项检查命中的具体原因。变体的排列顺序与
/// [`BaseVideo::is_valid_report`](BaseVideo::is_valid_report) 的检查顺序一致；
/// `code()` 提供稳定的整数码（1 起，按同一顺序编号），供外部系统记录。
#[derive(Debug, Clone, PartialEq)]
pub enum ValidityReason {
    /// 软件未登记，或版本不在已知列表中。
    UnknownSoftware,
    /// 录像开始时间不落在该软件版本的合法时间段内。
    TimeOutOfPeriod,
    /// 由其他格式录像转码而来。
    Translated,
    /// 校验和各字节完全相同，大概率是测试录像。
    TestChecksum,
    /// 被软件判定使用了辅助手段（`is_fair` 为假）。
    Unfair,
    /// 游戏模式不在该软件允许的白名单内。
    ModeNotAllowed { mode: u16, allowed: Vec<u16> },
    /// 事件数相对 3BV 过少（低于 10 倍），缺少操作细节。
    InsufficientDetail,
    /// 录像未完成。
    NotCompleted,
    /// 完全相同的 (dx, dy, 毫秒间隔) 连续出现至少 20 步，且占非零移动步至少 75%。
    RoboticMoves,
    /// 可测按键按住时长的中位数低于 30ms。
    MedianHoldTooShort,
    /// 极短按次数超过 10 次。
    TooManyUltraShortClicks,
    /// 极短按次数在 4 到 10 次之间，需要人工复核。
    SuspectUltraShortClicks,
    /// 可测按键按住时长的中位数在 30ms（含）到 40ms（不含）之间，需要人工复核。
    SuspectMedianHold,
    /// 至少 3 个可评估轨迹段中 75% 以上方向/转向熵偏低，需要人工复核。
    SuspectLowEntropyTrace,
    /// 鼠标移动事件太少（少于 20 个移动事件或 8 个非零移动步），无法评估轨迹特征。
    InsufficientTraceData,
    /// 事件时间非有限，或相邻事件时间间隔为负。
    InvalidEventTiming,
}

impl ValidityReason {
    /// 原因的稳定名称，与枚举变体名一致，供 Python 绑定与日志使用。
    pub fn name(&self) -> &'static str {
        match self {
            ValidityReason::UnknownSoftware => "UnknownSoftware",
            ValidityReason::TimeOutOfPeriod => "TimeOutOfPeriod",
            ValidityReason::Translated => "Translated",
            ValidityReason::TestChecksum => "TestChecksum",
            ValidityReason::Unfair => "Unfair",
            ValidityReason::ModeNotAllowed { .. } => "ModeNotAllowed",
            ValidityReason::InsufficientDetail => "InsufficientDetail",
            ValidityReason::NotCompleted => "NotCompleted",
            ValidityReason::RoboticMoves => "RoboticMoves",
            ValidityReason::MedianHoldTooShort => "MedianHoldTooShort",
            ValidityReason::TooManyUltraShortClicks => "TooManyUltraShortClicks",
            ValidityReason::SuspectUltraShortClicks => "SuspectUltraShortClicks",
            ValidityReason::SuspectMedianHold => "SuspectMedianHold",
            ValidityReason::SuspectLowEntropyTrace => "SuspectLowEntropyTrace",
            ValidityReason::InsufficientTraceData => "InsufficientTraceData",
            ValidityReason::InvalidEventTiming => "InvalidEventTiming",
        }
    }

    /// 原因的稳定整数码。带数据的变体（如 [`ValidityReason::ModeNotAllowed`]）
    /// 使用判别值；全部通过时无原因，码 0 保留给“通过”。
    pub fn code(&self) -> u8 {
        match self {
            ValidityReason::UnknownSoftware => 1,
            ValidityReason::TimeOutOfPeriod => 2,
            ValidityReason::Translated => 3,
            ValidityReason::TestChecksum => 4,
            ValidityReason::Unfair => 5,
            ValidityReason::ModeNotAllowed { .. } => 6,
            ValidityReason::InsufficientDetail => 7,
            ValidityReason::NotCompleted => 8,
            ValidityReason::RoboticMoves => 9,
            ValidityReason::MedianHoldTooShort => 10,
            ValidityReason::TooManyUltraShortClicks => 11,
            ValidityReason::SuspectUltraShortClicks => 12,
            ValidityReason::SuspectMedianHold => 13,
            ValidityReason::SuspectLowEntropyTrace => 14,
            ValidityReason::InsufficientTraceData => 15,
            ValidityReason::InvalidEventTiming => 16,
        }
    }

    /// 该原因对应的结论级别，与旧 [`BaseVideo::is_valid`](BaseVideo::is_valid) 及
    /// [`BaseVideo::user_mouse_trace_valid`](BaseVideo::user_mouse_trace_valid)
    /// 中同一检查的返回值一致。
    pub fn verdict(&self) -> Verdict {
        match self {
            ValidityReason::UnknownSoftware
            | ValidityReason::TimeOutOfPeriod
            | ValidityReason::Translated
            | ValidityReason::TestChecksum
            | ValidityReason::Unfair
            | ValidityReason::ModeNotAllowed { .. }
            | ValidityReason::NotCompleted
            | ValidityReason::RoboticMoves
            | ValidityReason::MedianHoldTooShort
            | ValidityReason::TooManyUltraShortClicks => Verdict::Fail,
            ValidityReason::InsufficientDetail
            | ValidityReason::SuspectUltraShortClicks
            | ValidityReason::SuspectMedianHold
            | ValidityReason::SuspectLowEntropyTrace
            | ValidityReason::InsufficientTraceData
            | ValidityReason::InvalidEventTiming => Verdict::Suspect,
        }
    }
}

/// [`BaseVideo::is_valid_report`](BaseVideo::is_valid_report) 的完整判定结果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidityReport {
    /// 结论，由第一个命中的原因决定，与旧 [`BaseVideo::is_valid`](BaseVideo::is_valid)
    /// 的返回值恒一致（见 `as_u8`）。
    pub verdict: Verdict,
    /// 首要原因：按旧 `is_valid` 短路顺序的第一个命中；全部通过时为 `None`。
    pub reason: Option<ValidityReason>,
    /// 全部命中原因，按检查顺序（优先级）排列，供人工复核。
    /// 可能包含首要原因之外、旧短路逻辑不会到达的次要原因。
    pub details: Vec<ValidityReason>,
}

/// 记录一个命中的原因：首个命中决定 verdict 与 reason，所有命中都进 details。
pub(crate) fn note_reason(report: &mut ValidityReport, reason: ValidityReason) {
    if report.reason.is_none() {
        report.verdict = reason.verdict();
        report.reason = Some(reason.clone());
    }
    report.details.push(reason);
}
