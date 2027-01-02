// 录像审核方法与鼠标轨迹特征检查
use super::base_video::BaseVideo;
use super::software_rules::{software_rule, valid_time_period, SoftwareRule};
use super::validity_report::{note_reason, ValidityReason, ValidityReport};
use crate::videos::types::Event;
use std::cmp::max;

/// 计算一段鼠标移动的方向熵和转向模式熵。
///
/// 输入是一段连续的 `mv` 坐标。少于32个非零位移或总路径长度少于32像素时返回 `None`，
/// 因为短轨迹本来就可能只朝一个方向，不能据此判断为程序化轨迹。
/// `Some(true)` 表示方向熵或转向模式熵低于复核阈值；`Some(false)` 表示两者都未低于阈值。
fn mouse_trace_segment_has_low_entropy(points: &[(u16, u16)]) -> Option<bool> {
    const MIN_SEGMENT_STEPS: usize = 32;
    const MIN_SEGMENT_DISTANCE_PX: f64 = 32.0;
    const DIRECTION_BINS: usize = 16;
    const TURN_SIGN_DEADBAND_RAD: f64 = 0.05235987755982989;
    const LOW_DIRECTION_ENTROPY: f64 = 0.15;
    const LOW_TURN_TRANSITION_ENTROPY: f64 = 0.20;

    let mut direction_counts = [0usize; DIRECTION_BINS];
    let mut turn_transition_counts = [0usize; 4];
    let mut headings = Vec::with_capacity(points.len().saturating_sub(1));
    let mut path_length = 0.0;

    for pair in points.windows(2) {
        let delta_x = pair[1].0 as f64 - pair[0].0 as f64;
        let delta_y = pair[1].1 as f64 - pair[0].1 as f64;
        if delta_x == 0.0 && delta_y == 0.0 {
            continue;
        }

        path_length += delta_x.hypot(delta_y);
        let heading = delta_y.atan2(delta_x);
        let direction_bin = (((heading + std::f64::consts::PI)
            / (2.0 * std::f64::consts::PI)
            * DIRECTION_BINS as f64) as usize)
            .min(DIRECTION_BINS - 1);
        direction_counts[direction_bin] += 1;
        headings.push(heading);
    }

    // 短路径的方向类别少是正常现象；不足32个有效步或32像素时，不根据熵推断轨迹真假。
    if headings.len() < MIN_SEGMENT_STEPS || path_length < MIN_SEGMENT_DISTANCE_PX {
        return None;
    }

    // 忽略小于3度的转向，降低像素取整导致的微小角度抖动。
    // 统计连续有效转向的四种变化：负转向接负/正转向、正转向接负/正转向。
    // 直线几乎没有有效转向；匀顺的样条曲线通常长期保持同一转向方向。
    let mut previous_turn_sign = 0i8;
    for pair in headings.windows(2) {
        let turn = (pair[1] - pair[0] + std::f64::consts::PI)
            .rem_euclid(2.0 * std::f64::consts::PI)
            - std::f64::consts::PI;
        let turn_sign = if turn > TURN_SIGN_DEADBAND_RAD {
            1
        } else if turn < -TURN_SIGN_DEADBAND_RAD {
            -1
        } else {
            0
        };
        if turn_sign != 0 {
            if previous_turn_sign != 0 {
                let transition = match (previous_turn_sign, turn_sign) {
                    (-1, -1) => 0,
                    (-1, 1) => 1,
                    (1, -1) => 2,
                    (1, 1) => 3,
                    _ => unreachable!(),
                };
                turn_transition_counts[transition] += 1;
            }
            previous_turn_sign = turn_sign;
        }
    }

    // Shannon 熵先量化各类别的出现比例 p，再计算 -Σ(p * ln(p)) / ln(类别数)。
    // 归一化结果在0到1之间：接近0表示几乎都落在少数类别，接近1表示分布较均匀。
    let normalized_entropy = |counts: &[usize]| {
        let total: usize = counts.iter().sum();
        if total == 0 {
            return 0.0;
        }
        let entropy = counts
            .iter()
            .filter(|&&count| count > 0)
            .map(|&count| {
                let probability = count as f64 / total as f64;
                -probability * probability.ln()
            })
            .sum::<f64>();
        entropy / (counts.len() as f64).ln()
    };

    // 特征1：方向熵。把每个非零位移的角度分入16个方向格（每格22.5度），统计方向分布。
    // 低于0.15表示位移高度集中于少数方向，直线或接近直线的轨迹容易触发。
    let direction_entropy = normalized_entropy(&direction_counts);
    // 特征2：转向模式熵。相邻方向变化超过3度才算有效转向，再统计左/右转向的4种连续组合。
    // 低于0.20表示转向组合集中，长期只向一侧平滑弯曲的轨迹容易触发。
    let turn_transition_entropy = normalized_entropy(&turn_transition_counts);
    // 0.15/0.20是用于筛查的经验阈值，不是生理学或真实用户的硬边界；低熵仅作为可疑段证据。
    Some(
        direction_entropy < LOW_DIRECTION_ENTROPY
            || turn_transition_entropy < LOW_TURN_TRANSITION_ENTROPY,
    )
}

impl<T> BaseVideo<T> {
    /// 按排名网站的自动审核规则检查录像。必须先调用 `analyse()`，再调用本方法。
    ///
    /// 检查顺序：
    /// 1. 检查录像软件是否支持，并按软件版本检查时间戳是否在合法时间段内，再检查校验和、是否公平及允许的游戏模式。
    /// 2. 检查录像事件是否足以提供操作细节，以及录像是否完成。
    /// 3. 最后调用 [`user_mouse_trace_valid`](Self::user_mouse_trace_valid)，检查重复移动、
    ///    按键按住时长、极短按次数和轨迹熵等鼠标特征。
    ///
    /// 本方法不检查校验码，也不能仅凭鼠标轨迹证明录像一定由真人操作。
    ///
    /// 返回值：
    /// - `0`：通过。通过当前自动检查，未发现已实现规则标记的异常；不代表绝对证明真实。
    /// - `1`：不通过。发现明确不符合规则的情况，例如录像未完成、软件/公平性校验失败，或鼠标特征达到不通过阈值。
    /// - `3`：可疑。无法确认或需要人工复核，例如操作细节不足、模式不在允许范围，或鼠标特征达到可疑阈值。
    pub fn is_valid(&self) -> u8 {
        // 不同软件版本的合法时间段不同，按software的具体版本查表；未登记的版本视为不合法
        let (period_start, period_end) = match valid_time_period(&self.software) {
            Ok(v) => v,
            Err(_) => return 1,
        };
        if !self.time_in_period(&period_start, &period_end) {
            return 1;
        }
        // 由其他录像转码而来的录像，不应该通过
        if self.translated {
            return 1;
        }
        // software是“软件名+版本号”，这里按软件名前缀判断，同时兼容不带版本号的旧值
        let software = self.software.as_str();
        if software.starts_with("Arbiter") {
            // 对于arbiter，开源界没有鉴定的能力，只能追溯
        } else if software.starts_with("Viennasweeper")
            || software.starts_with("Vienna Minesweeper")
        {
        } else if software.starts_with("0.97 beta")
            || software.starts_with("Minesweeper Clone 0.97")
            || software.starts_with("Minesweeper Clone 2006")
            || software.starts_with("Minesweeper Clone 2007")
        {
        } else if self.software == "Vibiter 0.1.1"
            || self.software == "Vibiter 0.2.0"
            || self.software == "Vibiter 0.2.1"
            || self.software == "Vibiter 0.2.2"
            || self.software == "Vibiter 0.3.0"
            || self.software == "Vibiter 0.3.1"
            || self.software == "Vibiter 0.5.0"
            || self.software == "Vibiter 0.5.1"
            || self.software == "Vibiter 0.6.0"
            || self.software == "Vibiter 0.6.1"
            || self.software == "Vibiter 0.6.2"
            || self.software == "Vibiter 0.6.3"
        {
            if self.checksum.iter().all(|&e| e == self.checksum[0]) {
                // 大概率是使用了测试用的校验和
                return 1;
            }
            if !self.is_fair {
                // 被软件判定使用了辅助手段
                return 1;
            }
            if self.mode != 0 {
                // Vibiter 只写入标准模式
                return 1;
            }
        } else if software.starts_with("元3.1.9") {
            if self.checksum.iter().all(|&e| e == self.checksum[0]) {
                // 大概率是使用了测试用的校验和
                return 1;
            }
            if !self.is_fair {
                // 被软件判定使用了辅助手段
                return 1;
            }
            if self.mode != 0 && self.mode != 5 {
                // 只允许标准、经典无猜
                return 1;
            }
        } else if self.software == "元3.1.11"
            || self.software == "元3.2.0"
            || self.software == "元3.2.1"
            || self.software == "元3.2.2"
            || self.software == "元3.3.1"
            || self.software == "元3.3.2"
            || self.software == "元3.3.3"
            || self.software == "元3.3.4"
        {
            if self.checksum.iter().all(|&e| e == self.checksum[0]) {
                // 大概率是使用了测试用的校验和
                return 1;
            }
            if !self.is_fair {
                // 被软件判定使用了辅助手段
                return 1;
            }
            if self.mode != 0 && self.mode != 5 && self.mode != 6 && self.mode != 10 {
                // 只允许标准、经典无猜、强无猜、弱可猜
                return 1;
            }
        } else {
            // 其他版本都不合法
            return 1;
        }

        if self.video_action_state_recorder.len() as f64 / (self.static_params.bbbv as f64) < 10.0 {
            // 缺少鼠标移动细节，报不确定
            return 3;
        }

        if !self.is_completed {
            return 1;
        }

        self.user_mouse_trace_valid()
    }

    /// 按 [`is_valid`](Self::is_valid) 的软件分支顺序收集校验和、公平性与模式命中原因，
    /// 供 [`is_valid_report`](Self::is_valid_report) 使用（不短路）。
    /// 允许模式取自 [`SoftwareRule::allowed_modes`]，空切片表示只追溯来源、不做检查。
    fn software_audit_reasons(&self, rule: &SoftwareRule) -> Vec<ValidityReason> {
        let mut reasons = Vec::new();
        let allowed = rule.allowed_modes;
        if allowed.is_empty() {
            return reasons;
        }
        let test_checksum = self
            .checksum
            .first()
            .map(|&first| self.checksum.iter().all(|&e| e == first))
            .unwrap_or(false);
        if test_checksum {
            // 大概率是使用了测试用的校验和
            reasons.push(ValidityReason::TestChecksum);
        }
        if !self.is_fair {
            // 被软件判定使用了辅助手段
            reasons.push(ValidityReason::Unfair);
        }
        if !allowed.contains(&self.mode) {
            reasons.push(ValidityReason::ModeNotAllowed {
                mode: self.mode,
                allowed: allowed.to_vec(),
            });
        }
        reasons
    }

    /// [`is_valid`](Self::is_valid) 的原因明细版本：逐项检查并返回全部命中原因。
    /// 必须先调用 `analyse()`，再调用本方法。
    ///
    /// 与旧方法的对应关系：
    /// - `verdict` 由第一个命中的原因决定，`verdict.as_u8()` 与 `is_valid()` 的返回值恒一致
    ///   （首个命中即旧短路顺序的第一个 return）。
    /// - `reason` 是首要原因；`details` 收集全部命中原因（不短路），供人工复核，
    ///   其中可能包含旧短路逻辑不会到达的次要原因。
    ///
    /// 各原因的含义与阈值依据见 [`ValidityReason`] 与
    /// [`user_mouse_trace_valid`](Self::user_mouse_trace_valid) 的文档。
    pub fn is_valid_report(&self) -> ValidityReport {
        let mut report = ValidityReport::default();
        // 与 is_valid 一致：软件未登记时只记 UnknownSoftware，不再进入软件分支检查。
        match software_rule(&self.software) {
            Some(rule) => {
                if !self.time_in_period(&rule.period.0.to_string(), &rule.period.1.to_string()) {
                    note_reason(&mut report, ValidityReason::TimeOutOfPeriod);
                }
                // 由其他录像转码而来的录像，不应该通过
                if self.translated {
                    note_reason(&mut report, ValidityReason::Translated);
                }
                for reason in self.software_audit_reasons(rule) {
                    note_reason(&mut report, reason);
                }
            }
            None => note_reason(&mut report, ValidityReason::UnknownSoftware),
        }
        if self.video_action_state_recorder.len() as f64 / (self.static_params.bbbv as f64) < 10.0 {
            // 缺少鼠标移动细节，报不确定
            note_reason(&mut report, ValidityReason::InsufficientDetail);
        }
        if !self.is_completed {
            note_reason(&mut report, ValidityReason::NotCompleted);
        }
        for reason in self.user_mouse_trace_valid_report() {
            note_reason(&mut report, reason);
        }
        report
    }

    /// 判断录像开始时间是否落在给定的合法时间段内。参数为秒，[`start_time`](Self::start_time)为微秒。
    fn time_in_period(&self, start_sec: &str, end_sec: &str) -> bool {
        let start = match start_sec.parse::<u64>() {
            Ok(v) => v * 1_000_000,
            Err(_) => return false,
        };
        let end = match end_sec.parse::<u64>() {
            Ok(v) => v * 1_000_000,
            Err(_) => return false,
        };
        self.start_time >= start && self.start_time <= end
    }

    /// 检查录像中的鼠标轨迹是否有明显程序化特征。
    ///
    /// ## 提取的特征与判定标准
    /// 1. **重复移动步长**：相邻移动事件的 `(dx, dy, 毫秒间隔)` 四舍五入到整数毫秒后作为
    ///    一个特征签名。若同一签名连续出现至少20步，且占所有非零移动步数至少75%，返回 `1`。
    ///    这是针对高度重复的合成移动的强信号；普通平滑移动不满足“完全相同”的要求。
    /// 2. **按键按住时长**：配对鼠标按下与抬起事件，计算每次 `抬起时间 - 按下时间`。
    ///    时长为0的记录不参与统计，因为录像格式可能把两事件量化到同一时间；负值或非有限时间返回 `3`。
    ///    可测时长至少5次才计算中位数：中位数低于30ms返回 `1`；30ms（含）到40ms（不含）返回 `3`；
    ///    40ms（含）以上不因该特征单独触发。300段公开录像中，逐录像中位数的P10为66.5ms，
    ///    总体中位数为80ms，因此30/40ms设在样本低分位以下作为保守筛查线，而非声称真人不会低于此值。
    ///    使用中位数而非最短按压，是为了降低偶发短按对判定的影响。
    /// 3. **极短按次数**：可测时长小于9.5ms计为一次（10ms阈值留0.5ms误差余量）。
    ///    最多3次忽略，4到10次返回 `3` 供复核，超过10次返回 `1`。
    ///    单次或少量极短按不作为作弊结论。
    /// 4. **轨迹方向熵与转向模式熵**：每段连续移动分别计算方向分布（16个方向格）和连续左右转向组合
    ///    （4种组合）的归一化 Shannon 熵。段至少32个非零步且路径长度至少32像素才参与统计；
    ///    熵低于方向0.15或转向0.20的段算低熵段。至少有3个可评估段，且其中至少75%为低熵段时返回 `3`。
    ///
    /// 熵阈值（0.15/0.20）及重复移动阈值（20步、75%）是启发式筛查值，未用样本训练或验证为分类边界；
    /// 按键时长阈值参考上述300段样本的分布。它们都不是所有真人操作的硬边界，也不能证明硬件或用户身份。
    /// 返回 `0` 仅表示这些特征未触发，不等于证明录像一定由真人操作。
    ///
    /// ## 返回值
    /// - `0`：特征未触发异常规则。
    /// - `1`：高度重复移动，或有足够按键样本且按住时长中位数低于30ms。
    /// - `3`：信息不足或出现需要人工复核的信号（中位数低于40ms、极短按过多、多个轨迹段低熵等）。
    ///
    /// 鼠标回报率和物理惯性无法从这些游戏录像可靠推断；本方法不对这两项作判断。
    pub fn user_mouse_trace_valid(&self) -> u8 {
        // 少于这些样本时不计算轨迹熵；这种情况返回“不确定”，不当作通过或作弊证据。
        const MIN_MOVE_EVENTS: usize = 20;
        const MIN_MOVING_STEPS: usize = 8;

        // 完全相同的(dx, dy, 毫秒间隔)连续出现20次，且占全部移动步数至少75%，
        // 视为明显机械重复并返回1。这里只抓很强的重复特征，不把普通平滑轨迹判假。
        const ROBOTIC_RUN_LENGTH: usize = 20;

        // 低于10ms的按压用于统计极短点击；最多3次忽略，4到10次要求复核，超过10次判不通过。
        // 另看可测按压时长的中位数，至少需要5次按压才计算，且排除被时间戳量化为0ms的时长。
        // 样本按压中位数主要落在60-100ms：低于40ms只作可疑复核，低于30ms判不通过；
        // 这是适配新手和高手样本的经验阈值，不单凭单次短按判定。
        const SHORT_CLICK_THRESHOLD_SECONDS: f64 = 0.01;
        const CLICK_TIME_ROUNDING_GUARD_SECONDS: f64 = 0.0005;
        const MAX_IGNORED_SHORT_CLICKS: usize = 3;
        const MAX_REVIEW_SHORT_CLICKS: usize = 10;
        const MIN_CLICK_HOLDS_FOR_MEDIAN: usize = 5;
        const SUSPECT_MEDIAN_HOLD_THRESHOLD_SECONDS: f64 = 0.04;
        const FAIL_MEDIAN_HOLD_THRESHOLD_SECONDS: f64 = 0.03;

        let mut move_events = 0;
        let mut moving_steps = 0;
        let mut longest_identical_run = 0;
        let mut identical_run = 0;
        let mut previous_signature: Option<(i64, i64, i64)> = None;
        let mut previous_move: Option<(u16, u16, f64)> = None;
        let mut button_down_times = [None; 3];
        let mut resolvable_short_clicks = 0;
        let mut measurable_click_holds = Vec::new();
        let mut current_segment = Vec::new();
        let mut low_entropy_segments = 0;
        let mut eligible_segments = 0;

        // 把连续的“mv”事件当作一段移动；按钮/其他鼠标事件会结束当前段。
        // 只统计达到长度和距离下限的段，避免短促的格间移动天然低熵而被计入。
        let mut record_segment = |points: &[(u16, u16)]| {
            if let Some(has_low_entropy) = mouse_trace_segment_has_low_entropy(points) {
                eligible_segments += 1;
                if has_low_entropy {
                    low_entropy_segments += 1;
                }
            }
        };

        for record in &self.video_action_state_recorder {
            let Some(Event::Mouse(mouse_event)) = &record.event else {
                continue;
            };
            let button_index = match mouse_event.mouse.as_str() {
                "lc" => Some((0, true)),
                "lr" => Some((0, false)),
                "rc" => Some((1, true)),
                "rr" => Some((1, false)),
                "mc" => Some((2, true)),
                "mr" => Some((2, false)),
                _ => None,
            };
            if let Some((index, is_down)) = button_index {
                record_segment(&current_segment);
                current_segment.clear();
                identical_run = 0;
                previous_signature = None;
                previous_move = None;
                if !record.time.is_finite() {
                    return 3;
                }
                if is_down {
                    button_down_times[index] = Some(record.time);
                } else if let Some(down_time) = button_down_times[index].take() {
                    let hold_time = record.time - down_time;
                    if !hold_time.is_finite() || hold_time < 0.0 {
                        return 3;
                    }
                    if hold_time > 0.0 {
                        measurable_click_holds.push(hold_time);
                        if hold_time
                            < SHORT_CLICK_THRESHOLD_SECONDS - CLICK_TIME_ROUNDING_GUARD_SECONDS
                        {
                            resolvable_short_clicks += 1;
                        }
                    }
                }
                continue;
            }
            if mouse_event.mouse != "mv" {
                record_segment(&current_segment);
                current_segment.clear();
                identical_run = 0;
                previous_signature = None;
                previous_move = None;
                continue;
            }
            move_events += 1;
            current_segment.push((mouse_event.x, mouse_event.y));
            if !record.time.is_finite() {
                return 3;
            }

            if let Some((last_x, last_y, last_time)) = previous_move {
                let delta_x = mouse_event.x as i64 - last_x as i64;
                let delta_y = mouse_event.y as i64 - last_y as i64;
                if delta_x != 0 || delta_y != 0 {
                    let delta_time = record.time - last_time;
                    if !delta_time.is_finite() || delta_time < 0.0 {
                        return 3;
                    }
                    moving_steps += 1;
                    let signature = (delta_x, delta_y, (delta_time * 1000.0).round() as i64);
                    if previous_signature == Some(signature) {
                        identical_run += 1;
                    } else {
                        identical_run = 1;
                        previous_signature = Some(signature);
                    }
                    longest_identical_run = max(longest_identical_run, identical_run);
                } else {
                    identical_run = 0;
                    previous_signature = None;
                }
            }
            previous_move = Some((mouse_event.x, mouse_event.y, record.time));
        }

        record_segment(&current_segment);

        if move_events < MIN_MOVE_EVENTS || moving_steps < MIN_MOVING_STEPS {
            return 3;
        }

        if resolvable_short_clicks > MAX_REVIEW_SHORT_CLICKS {
            return 1;
        }
        if resolvable_short_clicks > MAX_IGNORED_SHORT_CLICKS {
            return 3;
        }

        if measurable_click_holds.len() >= MIN_CLICK_HOLDS_FOR_MEDIAN {
            measurable_click_holds.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let middle = measurable_click_holds.len() / 2;
            let median_hold_time = if measurable_click_holds.len() % 2 == 0 {
                (measurable_click_holds[middle - 1] + measurable_click_holds[middle]) / 2.0
            } else {
                measurable_click_holds[middle]
            };
            // Ignore sub-nanosecond floating-point subtraction noise at exact boundaries.
            if FAIL_MEDIAN_HOLD_THRESHOLD_SECONDS - median_hold_time > 1e-9 {
                return 1;
            }
            if SUSPECT_MEDIAN_HOLD_THRESHOLD_SECONDS - median_hold_time > 1e-9 {
                return 3;
            }
        }

        // 至少有3段可评估轨迹，并且其中75%以上方向/转向熵低，才标记为需要复核。
        // 需要多个独立段是为了避免把单次直线移动或一次平滑转弯误当成自动化证据。
        if eligible_segments >= 3 && low_entropy_segments * 4 >= eligible_segments * 3 {
            return 3;
        }

        if longest_identical_run >= ROBOTIC_RUN_LENGTH
            && longest_identical_run * 4 >= moving_steps * 3
        {
            return 1;
        }

        0
    }

    /// [`user_mouse_trace_valid`](Self::user_mouse_trace_valid) 的原因明细版本：
    /// 完成相同的特征统计，返回全部命中原因（按原函数的判定顺序排列）。
    /// 特征含义与阈值依据见原函数文档。
    ///
    /// 与原函数的一致性约定：
    /// - 事件时间非有限时立即返回仅含 [`ValidityReason::InvalidEventTiming`] 的列表
    ///   （时间数据不可信，其余特征不判定），对应原函数的 `return 3`。
    /// - 移动样本不足时返回仅含 [`ValidityReason::InsufficientTraceData`] 的列表，
    ///   不做其余特征判定，对应原函数的 `return 3`。
    /// - 其余情况下收集全部命中原因；第一个命中的级别与原函数返回值一致。
    pub fn user_mouse_trace_valid_report(&self) -> Vec<ValidityReason> {
        // 常量与 user_mouse_trace_valid 保持一致；两处需同步修改。
        const MIN_MOVE_EVENTS: usize = 20;
        const MIN_MOVING_STEPS: usize = 8;
        const ROBOTIC_RUN_LENGTH: usize = 20;
        const SHORT_CLICK_THRESHOLD_SECONDS: f64 = 0.01;
        const CLICK_TIME_ROUNDING_GUARD_SECONDS: f64 = 0.0005;
        const MAX_IGNORED_SHORT_CLICKS: usize = 3;
        const MAX_REVIEW_SHORT_CLICKS: usize = 10;
        const MIN_CLICK_HOLDS_FOR_MEDIAN: usize = 5;
        const SUSPECT_MEDIAN_HOLD_THRESHOLD_SECONDS: f64 = 0.04;
        const FAIL_MEDIAN_HOLD_THRESHOLD_SECONDS: f64 = 0.03;

        let mut move_events = 0;
        let mut moving_steps = 0;
        let mut longest_identical_run = 0;
        let mut identical_run = 0;
        let mut previous_signature: Option<(i64, i64, i64)> = None;
        let mut previous_move: Option<(u16, u16, f64)> = None;
        let mut button_down_times = [None; 3];
        let mut resolvable_short_clicks = 0;
        let mut measurable_click_holds = Vec::new();
        let mut current_segment = Vec::new();
        let mut low_entropy_segments = 0;
        let mut eligible_segments = 0;

        let mut record_segment = |points: &[(u16, u16)]| {
            if let Some(has_low_entropy) = mouse_trace_segment_has_low_entropy(points) {
                eligible_segments += 1;
                if has_low_entropy {
                    low_entropy_segments += 1;
                }
            }
        };

        for record in &self.video_action_state_recorder {
            let Some(Event::Mouse(mouse_event)) = &record.event else {
                continue;
            };
            let button_index = match mouse_event.mouse.as_str() {
                "lc" => Some((0, true)),
                "lr" => Some((0, false)),
                "rc" => Some((1, true)),
                "rr" => Some((1, false)),
                "mc" => Some((2, true)),
                "mr" => Some((2, false)),
                _ => None,
            };
            if let Some((index, is_down)) = button_index {
                record_segment(&current_segment);
                current_segment.clear();
                identical_run = 0;
                previous_signature = None;
                previous_move = None;
                if !record.time.is_finite() {
                    return vec![ValidityReason::InvalidEventTiming];
                }
                if is_down {
                    button_down_times[index] = Some(record.time);
                } else if let Some(down_time) = button_down_times[index].take() {
                    let hold_time = record.time - down_time;
                    if !hold_time.is_finite() || hold_time < 0.0 {
                        return vec![ValidityReason::InvalidEventTiming];
                    }
                    if hold_time > 0.0 {
                        measurable_click_holds.push(hold_time);
                        if hold_time
                            < SHORT_CLICK_THRESHOLD_SECONDS - CLICK_TIME_ROUNDING_GUARD_SECONDS
                        {
                            resolvable_short_clicks += 1;
                        }
                    }
                }
                continue;
            }
            if mouse_event.mouse != "mv" {
                record_segment(&current_segment);
                current_segment.clear();
                identical_run = 0;
                previous_signature = None;
                previous_move = None;
                continue;
            }
            move_events += 1;
            current_segment.push((mouse_event.x, mouse_event.y));
            if !record.time.is_finite() {
                return vec![ValidityReason::InvalidEventTiming];
            }

            if let Some((last_x, last_y, last_time)) = previous_move {
                let delta_x = mouse_event.x as i64 - last_x as i64;
                let delta_y = mouse_event.y as i64 - last_y as i64;
                if delta_x != 0 || delta_y != 0 {
                    let delta_time = record.time - last_time;
                    if !delta_time.is_finite() || delta_time < 0.0 {
                        return vec![ValidityReason::InvalidEventTiming];
                    }
                    moving_steps += 1;
                    let signature = (delta_x, delta_y, (delta_time * 1000.0).round() as i64);
                    if previous_signature == Some(signature) {
                        identical_run += 1;
                    } else {
                        identical_run = 1;
                        previous_signature = Some(signature);
                    }
                    longest_identical_run = max(longest_identical_run, identical_run);
                } else {
                    identical_run = 0;
                    previous_signature = None;
                }
            }
            previous_move = Some((mouse_event.x, mouse_event.y, record.time));
        }

        record_segment(&current_segment);

        if move_events < MIN_MOVE_EVENTS || moving_steps < MIN_MOVING_STEPS {
            return vec![ValidityReason::InsufficientTraceData];
        }

        let mut reasons = Vec::new();
        if resolvable_short_clicks > MAX_REVIEW_SHORT_CLICKS {
            reasons.push(ValidityReason::TooManyUltraShortClicks);
        } else if resolvable_short_clicks > MAX_IGNORED_SHORT_CLICKS {
            reasons.push(ValidityReason::SuspectUltraShortClicks);
        }

        if measurable_click_holds.len() >= MIN_CLICK_HOLDS_FOR_MEDIAN {
            measurable_click_holds.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let middle = measurable_click_holds.len() / 2;
            let median_hold_time = if measurable_click_holds.len() % 2 == 0 {
                (measurable_click_holds[middle - 1] + measurable_click_holds[middle]) / 2.0
            } else {
                measurable_click_holds[middle]
            };
            // 与原函数一致：忽略亚纳秒级浮点减法噪声。
            if FAIL_MEDIAN_HOLD_THRESHOLD_SECONDS - median_hold_time > 1e-9 {
                reasons.push(ValidityReason::MedianHoldTooShort);
            } else if SUSPECT_MEDIAN_HOLD_THRESHOLD_SECONDS - median_hold_time > 1e-9 {
                reasons.push(ValidityReason::SuspectMedianHold);
            }
        }

        if eligible_segments >= 3 && low_entropy_segments * 4 >= eligible_segments * 3 {
            reasons.push(ValidityReason::SuspectLowEntropyTrace);
        }

        if longest_identical_run >= ROBOTIC_RUN_LENGTH
            && longest_identical_run * 4 >= moving_steps * 3
        {
            reasons.push(ValidityReason::RoboticMoves);
        }

        reasons
    }
}

#[cfg(test)]
mod tests {
    use super::{BaseVideo, ValidityReason};
    use crate::videos::software_rules::{valid_time_period, SOFTWARE_RULES};
    use crate::videos::types::VideoActionStateRecorder;

    fn vibiter_video() -> BaseVideo<Vec<Vec<i32>>> {
        let mut video = BaseVideo::<Vec<Vec<i32>>>::default();
        video.software = "Vibiter 0.2.2".to_string();
        video.start_time = 1797445359 * 1_000_000;
        video.is_completed = true;
        video.is_fair = true;
        video.mode = 0;
        video.checksum = vec![0x3b, 0x25, 0x2d, 0x2b, 0x3f, 0x2e, 0x6a, 0x6a];
        video.static_params.bbbv = 1;
        video.video_action_state_recorder = vec![VideoActionStateRecorder::default(); 10];
        video
    }

    #[test]
    fn vibiter_version_periods() {
        assert_eq!(
            valid_time_period("Vibiter 0.1.1").unwrap(),
            ("1797027162".to_string(), "1798070400".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.2.0").unwrap(),
            ("1797187632".to_string(), "1798070400".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.2.1").unwrap(),
            ("1797247440".to_string(), "1798070400".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.2.2").unwrap(),
            ("1797445359".to_string(), "1798934400".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.3.0").unwrap(),
            ("1797760383".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.3.1").unwrap(),
            ("1797768356".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.5.0").unwrap(),
            ("1798030551".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.5.1").unwrap(),
            ("1798201496".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.6.0").unwrap(),
            ("1798549494".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.6.1").unwrap(),
            ("1798644239".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.6.2").unwrap(),
            ("1798732452".to_string(), "4102415999".to_string())
        );
        assert_eq!(
            valid_time_period("Vibiter 0.6.3").unwrap(),
            ("1798841714".to_string(), "4102415999".to_string())
        );
    }

    #[test]
    fn vibiter_060_reaches_is_valid_checks() {
        let baseline = vibiter_video().is_valid();
        let mut video = vibiter_video();
        video.software = "Vibiter 0.6.0".to_string();
        video.start_time = 1798549494 * 1_000_000;
        assert_eq!(video.is_valid(), baseline);
        assert_ne!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_061_reaches_is_valid_checks() {
        let baseline = vibiter_video().is_valid();
        let mut video = vibiter_video();
        video.software = "Vibiter 0.6.1".to_string();
        video.start_time = 1798644239 * 1_000_000;
        assert_eq!(video.is_valid(), baseline);
        assert_ne!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_062_reaches_is_valid_checks() {
        let baseline = vibiter_video().is_valid();
        let mut video = vibiter_video();
        video.software = "Vibiter 0.6.2".to_string();
        video.start_time = 1798732452 * 1_000_000;
        assert_eq!(video.is_valid(), baseline);
        assert_ne!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_063_reaches_is_valid_checks() {
        let baseline = vibiter_video().is_valid();
        let mut video = vibiter_video();
        video.software = "Vibiter 0.6.3".to_string();
        video.start_time = 1798841714 * 1_000_000;
        assert_eq!(video.is_valid(), baseline);
        assert_ne!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_video_passes_is_valid() {
        assert_eq!(vibiter_video().is_valid(), 0);
    }

    #[test]
    fn vibiter_video_with_test_checksum_fails_is_valid() {
        let mut video = vibiter_video();
        video.checksum = vec![7; 177];
        assert_eq!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_video_unfair_fails_is_valid() {
        let mut video = vibiter_video();
        video.is_fair = false;
        assert_eq!(video.is_valid(), 1);
    }

    #[test]
    fn vibiter_video_nonstandard_mode_is_suspect() {
        let mut video = vibiter_video();
        video.mode = 1;
        assert_eq!(video.is_valid(), 1);
    }

    #[test]
    fn unlisted_vibiter_version_fails_is_valid() {
        let mut video = vibiter_video();
        video.software = "Vibiter development".to_string();
        assert_eq!(video.is_valid(), 1);
    }

    // is_valid_report 与旧 is_valid 的恒等性：verdict 由首个命中原因决定，
    // 两者在每个场景下必须一致，且 reason 与 details 语义正确。
    #[test]
    fn is_valid_report_matches_is_valid() {
        // 未登记软件：查表失败，reason 为 UnknownSoftware
        let mut video = vibiter_video();
        video.software = "SomeUnknownSoft 1.0".to_string();
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::UnknownSoftware));

        // 时间戳越界
        let mut video = vibiter_video();
        video.start_time = 0;
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::TimeOutOfPeriod));

        // 转码录像
        let mut video = vibiter_video();
        video.translated = true;
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::Translated));

        // 测试校验和：各字节完全相同
        let mut video = vibiter_video();
        video.checksum = vec![1, 1, 1, 1];
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::TestChecksum));

        // 被软件判定使用辅助手段
        let mut video = vibiter_video();
        video.is_fair = false;
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::Unfair));

        // 模式不在白名单
        let mut video = vibiter_video();
        video.mode = 1;
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(
            report.reason,
            Some(ValidityReason::ModeNotAllowed {
                mode: 1,
                allowed: vec![0]
            })
        );

        // 未完成
        let mut video = vibiter_video();
        video.is_completed = false;
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 1);
        assert_eq!(report.reason, Some(ValidityReason::NotCompleted));

        // 软件各项通过，但夹具没有移动事件：轨迹样本不足，两者都返回 3
        let video = vibiter_video();
        assert_eq!(video.is_valid(), 3);
        let report = video.is_valid_report();
        assert_eq!(report.verdict.as_u8(), 3);
        assert_eq!(report.reason, Some(ValidityReason::InsufficientTraceData));
        assert!(report.details.contains(&ValidityReason::InsufficientTraceData));

        // details 不短路：未完成与轨迹样本不足应同时被收集
        let mut video = vibiter_video();
        video.is_completed = false;
        let report = video.is_valid_report();
        assert!(report.details.contains(&ValidityReason::NotCompleted));
        assert!(report.details.contains(&ValidityReason::InsufficientTraceData));
    }

    #[test]
    fn user_mouse_trace_valid_report_collects_reasons() {
        // 夹具没有任何事件：移动样本不足，只返回 InsufficientTraceData
        let video = vibiter_video();
        assert_eq!(
            video.user_mouse_trace_valid_report(),
            vec![ValidityReason::InsufficientTraceData]
        );
    }

    // 表驱动的软件审核必须与旧的 if/else 分支链逐组合等价。
    // legacy_software_reasons 复刻重构前 is_valid 的软件分支链，返回该软件版本应命中的原因名
    // （按旧链的检查顺序）；空列表表示软件层放行。
    fn legacy_software_reasons(
        software: &str,
        test_checksum: bool,
        is_fair: bool,
        mode: u16,
    ) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if software.starts_with("Arbiter")
            || software.starts_with("Viennasweeper")
            || software.starts_with("Vienna Minesweeper")
            || software.starts_with("0.97 beta")
            || software.starts_with("Minesweeper Clone 0.97")
            || software.starts_with("Minesweeper Clone 2006")
            || software.starts_with("Minesweeper Clone 2007")
        {
            // 开源界没有鉴定能力，只追溯
            return reasons;
        }
        let allowed: &[u16] = if software == "Vibiter 0.1.1"
            || software == "Vibiter 0.2.0"
            || software == "Vibiter 0.2.1"
            || software == "Vibiter 0.2.2"
            || software == "Vibiter 0.3.0"
            || software == "Vibiter 0.3.1"
            || software == "Vibiter 0.5.0"
            || software == "Vibiter 0.5.1"
            || software == "Vibiter 0.6.0"
            || software == "Vibiter 0.6.1"
            || software == "Vibiter 0.6.2"
            || software == "Vibiter 0.6.3"
        {
            &[0]
        } else if software.starts_with("元3.1.9") {
            &[0, 5]
        } else if software == "元3.1.11"
            || software == "元3.2.0"
            || software == "元3.2.1"
            || software == "元3.2.2"
            || software == "元3.3.1"
            || software == "元3.3.2"
            || software == "元3.3.3"
            || software == "元3.3.4"
        {
            &[0, 5, 6, 10]
        } else {
            // 其他版本都不合法
            reasons.push("UnknownSoftware");
            return reasons;
        };
        if test_checksum {
            reasons.push("TestChecksum");
        }
        if !is_fair {
            reasons.push("Unfair");
        }
        if !allowed.contains(&mode) {
            reasons.push("ModeNotAllowed");
        }
        reasons
    }

    #[test]
    fn software_rules_are_unique() {
        for (i, a) in SOFTWARE_RULES.iter().enumerate() {
            for b in SOFTWARE_RULES.iter().skip(i + 1) {
                assert_ne!(a.software, b.software, "SOFTWARE_RULES 中存在重复的版本");
            }
        }
    }

    #[test]
    fn software_rules_match_legacy_branch_chain() {
        for rule in SOFTWARE_RULES {
            for mode in [0u16, 1, 5, 6, 10] {
                for is_fair in [true, false] {
                    for test_checksum in [false, true] {
                        let mut video = vibiter_video();
                        video.software = rule.software.to_string();
                        // 起点时刻合法；夹具 10 个事件 / 3BV 1 = 10，不触发“细节不足”
                        video.start_time = rule.period.0 * 1_000_000;
                        video.mode = mode;
                        video.is_fair = is_fair;
                        video.checksum = if test_checksum {
                            vec![7; 8]
                        } else {
                            vec![1, 2, 3, 4, 5, 6, 7, 8]
                        };
                        let expected =
                            legacy_software_reasons(rule.software, test_checksum, is_fair, mode);
                        let report = video.is_valid_report();
                        // 已登记且时间在段内：不应出现这两类原因
                        assert!(!report.details.contains(&ValidityReason::UnknownSoftware));
                        assert!(!report.details.contains(&ValidityReason::TimeOutOfPeriod));
                        // 软件层命中原因必须与旧链完全一致（顺序也一致）
                        let got: Vec<&str> = report
                            .details
                            .iter()
                            .map(|r| r.name())
                            .filter(|name| {
                                matches!(
                                    *name,
                                    "UnknownSoftware" | "TestChecksum" | "Unfair" | "ModeNotAllowed"
                                )
                            })
                            .collect();
                        assert_eq!(
                            got,
                            expected,
                            "{} mode={} fair={} checksum={}",
                            rule.software,
                            mode,
                            is_fair,
                            test_checksum
                        );
                        // 旧 is_valid：软件层命中即返回 1；放行后落到轨迹检查，夹具无事件，判为可疑 3
                        assert_eq!(
                            video.is_valid(),
                            if expected.is_empty() { 3 } else { 1 },
                            "{} mode={} fair={} checksum={}",
                            rule.software,
                            mode,
                            is_fair,
                            test_checksum
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn unregistered_software_is_rejected() {
        let mut video = vibiter_video();
        video.software = "元3.9.9".to_string();
        assert_eq!(video.is_valid(), 1);
        let report = video.is_valid_report();
        assert_eq!(report.reason, Some(ValidityReason::UnknownSoftware));
    }
}
