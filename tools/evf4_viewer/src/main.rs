//! EVF v4 查看器。
//!
//! 用法：
//! - `evf4_viewer.exe <file.evf>`：直接带路径运行；
//! - 把 `.evf` 文件拖到 `evf4_viewer.exe` 图标上（Windows 会把路径作为 argv[1] 传入）。
//!
//! 输出内容：
//! 1. EVF 4 头部的全部字段（含标志位逐位展开、取值与字段来源）；
//! 2. 事件流的首尾若干条（中间省略），每条打印类型、时间、像素坐标、格子坐标等原始数据；
//! 3. 复用仓库 `base/src/videos/evf_video.rs` 的 parse 与 analyse 得到的统计、校验结果。

use std::collections::BTreeMap;
use std::io::Write;
use std::panic;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;

use ms_toollib::videos::NewSomeVideo2;
use ms_toollib::{Event, EvfVideo, VideoActionStateRecorder};

/// 事件流开头打印的条数。
const HEAD_EVENTS: usize = 10;
/// 事件流结尾打印的条数。
const TAIL_EVENTS: usize = 10;
/// 本工具只解析 EVF v4。
const EVF_VERSION: u8 = 4;

type ViewerError = (String, u8);

// ---------------------------------------------------------------------------
// panic 兜底：库内部有 panic!() 分支（例如损坏文件的事件类型字节非法），
// 这里统一捕获，转成中文提示，避免向用户抛出调用栈。
// ---------------------------------------------------------------------------

static LAST_PANIC: Mutex<Option<String>> = Mutex::new(None);

fn install_panic_hook() {
    panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "内部断言失败".to_string()
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "未知位置".to_string());
        let payload = if payload.trim().is_empty() {
            "内部断言失败".to_string()
        } else {
            payload
        };
        *LAST_PANIC.lock().unwrap() = Some(format!("{}（{}）", payload, location));
        // 不打印默认的 panic 信息与调用栈。
    }));
}

fn guarded<R, F: FnOnce() -> R>(f: F) -> Result<R, String> {
    match panic::catch_unwind(panic::AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(_) => Err(LAST_PANIC
            .lock()
            .unwrap()
            .take()
            .unwrap_or_else(|| "内部断言失败".to_string())),
    }
}

// ---------------------------------------------------------------------------
// Windows 控制台 UTF-8
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn set_console_utf8() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleOutputCP(code_page: u32) -> i32;
        fn SetConsoleCP(code_page: u32) -> i32;
    }
    // 65001 = UTF-8。失败（例如输出被重定向）时无需处理。
    unsafe {
        SetConsoleOutputCP(65001);
        SetConsoleCP(65001);
    }
}

#[cfg(not(windows))]
fn set_console_utf8() {}

// ---------------------------------------------------------------------------
// 退出前暂停：拖放运行时控制台窗口不能一闪而过。
// 仅当标准输入接在控制台上时才等待按键；输出/输入被重定向（脚本、CI）时直接返回，
// 避免自动化调用被卡住。
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn wait_for_any_key() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> isize;
        fn GetConsoleMode(h_console_handle: isize, lp_mode: *mut u32) -> i32;
    }
    #[link(name = "msvcrt")]
    extern "C" {
        fn _getch() -> i32;
    }
    // STD_INPUT_HANDLE = (DWORD)-10
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut mode = 0u32;
    let is_console = unsafe { GetConsoleMode(handle, &mut mode) } != 0;
    if is_console {
        unsafe {
            _getch();
        }
    }
}

#[cfg(not(windows))]
fn wait_for_any_key() {
    use std::io::Read;
    let mut buf = [0u8; 1];
    let _ = std::io::stdin().read(&mut buf);
}

fn pause_before_exit() {
    let _ = std::io::stdout().flush();
    println!();
    println!("按任意键退出...");
    let _ = std::io::stdout().flush();
    wait_for_any_key();
}

// ---------------------------------------------------------------------------
// 输出排版小工具
// ---------------------------------------------------------------------------

fn is_wide_char(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1FAFF
        | 0x20000..=0x3FFFD)
}

/// 中文占两列的显示宽度，用于对齐键值对。
fn display_width(s: &str) -> usize {
    s.chars()
        .map(|c| if is_wide_char(c) { 2 } else { 1 })
        .sum()
}

fn kv(key: &str, value: impl AsRef<str>) -> String {
    let value = value.as_ref();
    let pad = 34usize.saturating_sub(display_width(key));
    format!("    {}{} : {}", key, " ".repeat(pad), value)
}

fn section(title: &str) {
    println!();
    println!("=== {} ===", title);
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "(空)".to_string();
    }
    bytes
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 打印较长的十六进制字段，每行 16 字节，续行与键值对的值列对齐。
fn print_hex_field(label: &str, bytes: &[u8]) {
    if bytes.is_empty() {
        println!("{}", kv(label, "(空)"));
        return;
    }
    let indent = 4 + display_width(label).max(34) + 3;
    for (i, chunk) in bytes.chunks(16).enumerate() {
        let text = chunk
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" ");
        if i == 0 {
            println!(
                "{}",
                kv(label, format!("{}（共 {} 字节）", text, bytes.len()))
            );
        } else {
            println!("{}{}", " ".repeat(indent), text);
        }
    }
}

fn bits8(byte: u8) -> String {
    let s = format!("{:08b}", byte);
    format!("0b{}_{}", &s[0..4], &s[4..8])
}

/// 微秒时间戳 -> UTC 字符串。
fn fmt_utc_us(us: u64) -> String {
    if us == 0 {
        return "0（未记录）".to_string();
    }
    let secs = (us / 1_000_000) as i64;
    let sub_us = us % 1_000_000;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:06} UTC",
        year,
        month,
        day,
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60,
        sub_us
    )
}

/// Howard Hinnant 的 civil_from_days 算法。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn mode_name(mode: u16) -> &'static str {
    match mode {
        0 => "标准",
        1 => "upk",
        2 => "cheat",
        3 => "Density（维也纳）",
        4 => "win7",
        5 => "竞争可解（Competitive Solvable）",
        6 => "强无猜（Strong Solvable）",
        7 => "弱无猜（Weak Solvable）",
        8 => "准无猜（To Be Solvable）",
        9 => "强可猜（Strong Guessable）",
        10 => "弱可猜（Weak Guessable）",
        11 => "递归（Chording Recursive）",
        12 => "递归标雷（Flag Recursive）",
        13 => "递归双击标雷（Chording Flag Recursive）",
        14 => "可解递归双击（Solvable Chording Recursive）",
        15 => "可解递归标雷（Solvable Flag Recursive）",
        16 => "可解递归双击标雷（Solvable Chording Flag Recursive）",
        65535 => "无规则",
        _ => "保留值",
    }
}

fn level_name(level: u8) -> &'static str {
    match level {
        3 => "初级",
        4 => "中级",
        5 => "高级",
        6 => "自定义",
        _ => "未知",
    }
}

// ---------------------------------------------------------------------------
// 按 EVF v4 格式直接解码头部
//
// 说明：`base/src/videos/evf_video.rs::parse_v4` 已经把绝大多数头字段写进了
// `EvfVideo.data` 的公开字段，本工具优先使用库字段。但库里丢弃了：
//   - 两个“标志字节”的原始值与保留位；
//   - 自定义指标（custom index）的键名列表；
//   - 事件区在文件中的起始偏移；
// 因此这里按 v4 格式再走一遍头部（字节顺序、字节序、translated 时多出两个字符串
// 等细节都与 parse_v4 完全一致），并在输出里标注字段来源；解析完成后还会与库字段
// 逐项比对，确保两套结果一致。
// ---------------------------------------------------------------------------

struct Cursor<'a> {
    data: &'a [u8],
    off: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Cursor { data, off: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let start = self.off;
        let end = start
            .checked_add(n)
            .ok_or_else(|| "头部长度计算溢出".to_string())?;
        if end > self.data.len() {
            return Err(format!(
                "头部在偏移 0x{:04X} 处需要 {} 字节，但文件只剩 {} 字节（文件可能被截断）",
                start,
                n,
                self.data.len().saturating_sub(start)
            ));
        }
        self.off = end;
        Ok(&self.data[start..end])
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, String> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// 读取以 '\0' 结尾的 UTF-8 字符串（与库的 get_utf8_c_string 行为一致：会吃掉结尾的 '\0'）。
    fn c_string(&mut self) -> Result<String, String> {
        let start = self.off;
        let pos = self.data[start..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| {
                format!(
                    "头部字符串缺少结尾的 \\0（起始偏移 0x{:04X}，文件可能被截断）",
                    start
                )
            })?;
        let bytes = &self.data[start..start + pos];
        self.off = start + pos + 1;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| format!("头部字符串不是合法 UTF-8（起始偏移 0x{:04X}）", start))
    }
}

struct Evf4Header {
    summary: u8,
    settings: u8,
    height: u8,
    width: u8,
    mine_num: u16,
    cell_pixel_size: u8,
    mode: u16,
    bbbv: u16,
    rtime_ms: u32,
    country: String,
    start_time: u64,
    end_time: u64,
    translated: bool,
    software: String,
    translate_software: String,
    original_encoding: String,
    player_identifier: String,
    race_identifier: String,
    unique_identifier: String,
    device_uuid: Vec<u8>,
    board_bitmap: Vec<u8>,
    custom_indices: Vec<String>,
    events_offset: usize,
}

fn probe_header(data: &[u8]) -> Result<Evf4Header, String> {
    let mut c = Cursor::new(data);
    let version = c.u8()?;
    if version != EVF_VERSION {
        return Err(format!("头部版本号为 {}，不是 EVF 4", version));
    }
    // 2. 摘要字节
    let summary = c.u8()?;
    // 3. 游戏设置字节
    let settings = c.u8()?;
    // 4~9. 行、列、雷数、格子像素、模式、3BV
    let height = c.u8()?;
    let width = c.u8()?;
    let mine_num = c.u16()?;
    let cell_pixel_size = c.u8()?;
    let mode = c.u16()?;
    let bbbv = c.u16()?;
    // 10. 真实用时
    let rtime_ms = c.u32()?;
    // 11. 国家代码（定长 2 字节 UTF-8）
    let country = String::from_utf8(c.take(2)?.to_vec())
        .map_err(|_| "国家代码字段不是合法 UTF-8".to_string())?;
    // 12~13. 起止时间戳
    let start_time = c.u64()?;
    let end_time = c.u64()?;
    // 14. 软件名
    let software = c.c_string()?;
    let translated = summary & 0b0000_1000 != 0;
    // 15~16. 仅转码录像存在
    let (translate_software, original_encoding) = if translated {
        (c.c_string()?, c.c_string()?)
    } else {
        (String::new(), String::new())
    };
    // 17~19. 玩家、比赛、唯一标识
    let player_identifier = c.c_string()?;
    let race_identifier = c.c_string()?;
    let unique_identifier = c.c_string()?;
    // 20~21. 设备 uuid
    let uuid_len = c.u16()? as usize;
    let device_uuid = c.take(uuid_len)?.to_vec();
    // 22. 初始局面雷位图
    let bitmap_len = (height as usize * width as usize + 7) / 8;
    let board_bitmap = c.take(bitmap_len)?.to_vec();
    // 23~24. 自定义指标键名
    let index_num = c.u16()? as usize;
    let mut custom_indices = Vec::new();
    for _ in 0..index_num {
        custom_indices.push(c.c_string()?);
    }
    Ok(Evf4Header {
        summary,
        settings,
        height,
        width,
        mine_num,
        cell_pixel_size,
        mode,
        bbbv,
        rtime_ms,
        country,
        start_time,
        end_time,
        translated,
        software,
        translate_software,
        original_encoding,
        player_identifier,
        race_identifier,
        unique_identifier,
        device_uuid,
        board_bitmap,
        custom_indices,
        events_offset: c.off,
    })
}

fn bitmap_mine_count(bytes: &[u8], total_bits: usize) -> usize {
    let mut count = 0;
    for i in 0..total_bits {
        let byte = match bytes.get(i / 8) {
            Some(b) => *b,
            None => break,
        };
        if byte & (1 << (7 - (i % 8))) != 0 {
            count += 1;
        }
    }
    count
}

// ---------------------------------------------------------------------------
// 解析错误的中文描述
// ---------------------------------------------------------------------------

fn describe_parse_error(e: &ms_toollib::ErrReadVideoReason) -> String {
    use ms_toollib::ErrReadVideoReason as R;
    match e {
        R::CanNotFindFile => "找不到文件".to_string(),
        R::FileIsTooShort => {
            "文件被截断或已损坏：解析过程中提前到达文件末尾（可能下载不完整）".to_string()
        }
        R::FileIsNotRmv => "文件不是有效的扫雷录像".to_string(),
        R::FileIsEmpty => "文件为空".to_string(),
        R::InvalidBoardSize => "录像中的局面尺寸非法（宽高或格子像素超出 EVF 规定范围）".to_string(),
        R::InvalidLevel => "录像中的难度等级非法".to_string(),
        R::InvalidParams => "录像参数非法，头部字段无法解析".to_string(),
        R::InvalidVideoEvent => "录像事件流非法（出现未知的事件类型或数据错位）".to_string(),
        R::InvalidMinePosition => "录像中的雷位数据非法".to_string(),
        R::VersionBackward => "录像版本高于本工具支持的范围（仅支持 EVF 4）".to_string(),
        R::Utf8Error => "录像头部的字符串不是合法 UTF-8（文件可能损坏）".to_string(),
    }
}

// ---------------------------------------------------------------------------
// 打印：文件信息与头部
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn print_file_info(path: &Path, file_size: usize, version: u8) {
    section("文件信息");
    let abs = std::path::absolute(path)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string());
    println!("{}", kv("路径", abs));
    println!("{}", kv("文件大小", format!("{} 字节", file_size)));
    println!(
        "{}",
        kv("格式版本", format!("{}（原始字节 0x{:02X}）", version, version))
    );
}

fn print_flag_byte(
    name: &str,
    offset_label: &str,
    raw: u8,
    bits: &[(u8, &str, bool, String)],
    reserved_mask: u8,
) {
    println!();
    println!("{}（偏移 {}，1 字节）", name, offset_label);
    println!("{}", kv("原始值", format!("0x{:02X} = {}", raw, bits8(raw))));
    for (bit, label, value, note) in bits {
        println!(
            "{}",
            kv(
                label,
                format!(
                    "bit{} = {} ({}) {}",
                    bit,
                    if *value { 1 } else { 0 },
                    if *value { "true" } else { "false" },
                    note
                )
            )
        );
    }
    let reserved = raw & reserved_mask;
    println!(
        "{}",
        kv("保留位", format!("{} = {}", bits8(reserved), reserved))
    );
}

fn print_header(header: &Evf4Header, video: &EvfVideo, nf_bit_trusted: bool) {
    let data = &video.data;

    section("头部：标志字节（来源：按 EVF v4 格式直接解码原始字节）");
    let bit4 = header.summary & 0b0001_0000 != 0;
    print_flag_byte(
        "[头部摘要字节]",
        "0x0001",
        header.summary,
        &[
            (
                7,
                "completed（是否扫完）",
                header.summary & 0b1000_0000 != 0,
                "库字段 is_completed".to_string(),
            ),
            (
                6,
                "official（是否正式）",
                header.summary & 0b0100_0000 != 0,
                "库字段 is_official".to_string(),
            ),
            (
                5,
                "fair（是否公平完成）",
                header.summary & 0b0010_0000 != 0,
                "库字段 is_fair".to_string(),
            ),
            (
                4,
                "NF（是否盲扫）",
                bit4,
                if nf_bit_trusted {
                    "该位可信，库字段 nf = Some(此位)".to_string()
                } else {
                    "该位不可信（此软件版本的 NF 位不可靠），库字段 nf = None".to_string()
                },
            ),
            (
                3,
                "translated（是否转码）",
                header.summary & 0b0000_1000 != 0,
                "库字段 translated".to_string(),
            ),
        ],
        0b0000_0111,
    );

    let bit7 = header.settings & 0b1000_0000 != 0;
    let bit6 = header.settings & 0b0100_0000 != 0;
    let bit5 = header.settings & 0b0010_0000 != 0;
    print_flag_byte(
        "[游戏设置字节]",
        "0x0002",
        header.settings,
        &[
            (
                7,
                "问号设置位",
                bit7,
                format!("库字段 use_question = {}", data.use_question),
            ),
            (
                6,
                "光标限制位",
                bit6,
                format!("库字段 use_cursor_pos_lim = {}", data.use_cursor_pos_lim),
            ),
            (
                5,
                "触雷重开位",
                bit5,
                format!("库字段 use_auto_replay = {}", data.use_auto_replay),
            ),
        ],
        0b0001_1111,
    );

    section("头部：基础字段（来源：ms_toollib 解析结果 EvfVideo.data）");
    println!("{}", kv("行数 height（rows）", header.height.to_string()));
    println!("{}", kv("列数 width（columns）", header.width.to_string()));
    println!(
        "{}",
        kv(
            "雷数 mine_num",
            format!("{}（局面位图按位统计 = {}）", data.mine_num, bitmap_mine_count(&header.board_bitmap, header.height as usize * header.width as usize))
        )
    );
    println!(
        "{}",
        kv(
            "难度 level",
            format!("{}（{}）", data.level, level_name(data.level))
        )
    );
    println!(
        "{}",
        kv(
            "格子像素尺寸 cell_pixel_size",
            format!(
                "{}（局面像素尺寸 {} × {}）",
                data.cell_pixel_size,
                header.height as usize * header.cell_pixel_size as usize,
                header.width as usize * header.cell_pixel_size as usize
            )
        )
    );
    println!(
        "{}",
        kv(
            "游戏模式 mode",
            format!("{}（{}）", data.mode, mode_name(data.mode))
        )
    );
    println!(
        "{}",
        kv(
            "3BV（头部静态指标 bbbv）",
            data.static_params.bbbv.to_string()
        )
    );
    println!(
        "{}",
        kv(
            "真实用时 rtime",
            format!(
                "{} ms = {:.3} s",
                data.game_dynamic_params.rtime_ms, data.game_dynamic_params.rtime
            )
        )
    );
    println!("{}", kv("国家 country", format!("'{}'", data.country)));
    println!(
        "{}",
        kv(
            "开始时间戳 start_time",
            format!("{}（{}）", data.start_time, fmt_utc_us(data.start_time))
        )
    );
    println!(
        "{}",
        kv(
            "结束时间戳 end_time",
            format!("{}（{}）", data.end_time, fmt_utc_us(data.end_time))
        )
    );
    if data.end_time > data.start_time {
        println!(
            "{}",
            kv(
                "起止时间差",
                format!("{:.3} s", (data.end_time - data.start_time) as f64 / 1e6)
            )
        );
    }

    section("头部：标识与文本字段（来源：ms_toollib 解析结果 EvfVideo.data）");
    println!("{}", kv("software", format!("'{}'", data.software)));
    println!(
        "{}",
        kv(
            "translated（bit3）",
            format!(
                "{}（{}）",
                data.translated,
                if data.translated {
                    "转码录像，头部含转码软件与原始编码"
                } else {
                    "非转码录像，头部无转码软件与原始编码字段"
                }
            )
        )
    );
    println!(
        "{}",
        kv(
            "translate_software",
            if data.translated {
                format!("'{}'", data.translate_software)
            } else {
                "'（不存在）'".to_string()
            }
        )
    );
    println!(
        "{}",
        kv(
            "original_encoding",
            if data.translated {
                format!("'{}'", data.original_encoding)
            } else {
                "'（不存在）'".to_string()
            }
        )
    );
    println!(
        "{}",
        kv("player_identifier", format!("'{}'", data.player_identifier))
    );
    println!(
        "{}",
        kv("race_identifier", format!("'{}'", data.race_identifier))
    );
    println!(
        "{}",
        kv("unique_identifier", format!("'{}'", data.unique_identifier))
    );

    section("头部：设备、初始局面与自定义指标（来源：按 EVF v4 格式直接解码原始字节）");
    println!(
        "{}",
        kv(
            "device_uuid 长度",
            format!("{} 字节", header.device_uuid.len())
        )
    );
    print_hex_field("device_uuid（hex）", &header.device_uuid);
    println!(
        "{}",
        kv(
            "局面位图长度",
            format!(
                "ceil({} × {} / 8) = {} 字节",
                header.height,
                header.width,
                header.board_bitmap.len()
            )
        )
    );
    print_hex_field("局面位图（hex）", &header.board_bitmap);
    println!(
        "{}",
        kv(
            "自定义指标数量",
            header.custom_indices.len().to_string()
        )
    );
    for (i, key) in header.custom_indices.iter().enumerate() {
        println!("{}", kv(&format!("自定义指标[{}]", i), format!("'{}'", key)));
    }
}

/// 头部自解结果与库字段逐项比对，返回不一致项的描述；全部一致时返回空向量。
fn compare_header_with_library(header: &Evf4Header, video: &EvfVideo) -> Vec<String> {
    let data = &video.data;
    let mut diff = Vec::new();
    let mut check = |name: &str, probe: String, lib: String| {
        if probe != lib {
            diff.push(format!("{}：自解头 = {}，库 = {}", name, probe, lib));
        }
    };
    check(
        "height",
        header.height.to_string(),
        data.height.to_string(),
    );
    check("width", header.width.to_string(), data.width.to_string());
    check(
        "mine_num",
        header.mine_num.to_string(),
        data.mine_num.to_string(),
    );
    check(
        "cell_pixel_size",
        header.cell_pixel_size.to_string(),
        data.cell_pixel_size.to_string(),
    );
    check("mode", header.mode.to_string(), data.mode.to_string());
    check(
        "bbbv",
        header.bbbv.to_string(),
        data.static_params.bbbv.to_string(),
    );
    check(
        "rtime_ms",
        header.rtime_ms.to_string(),
        data.game_dynamic_params.rtime_ms.to_string(),
    );
    check("country", header.country.clone(), data.country.clone());
    check(
        "start_time",
        header.start_time.to_string(),
        data.start_time.to_string(),
    );
    check(
        "end_time",
        header.end_time.to_string(),
        data.end_time.to_string(),
    );
    check("software", header.software.clone(), data.software.clone());
    check(
        "translated",
        header.translated.to_string(),
        data.translated.to_string(),
    );
    if header.translated {
        check(
            "translate_software",
            header.translate_software.clone(),
            data.translate_software.clone(),
        );
        check(
            "original_encoding",
            header.original_encoding.clone(),
            data.original_encoding.clone(),
        );
    }
    check(
        "player_identifier",
        header.player_identifier.clone(),
        data.player_identifier.clone(),
    );
    check(
        "race_identifier",
        header.race_identifier.clone(),
        data.race_identifier.clone(),
    );
    check(
        "unique_identifier",
        header.unique_identifier.clone(),
        data.unique_identifier.clone(),
    );
    check(
        "device_uuid",
        hex(&header.device_uuid),
        hex(&data.device_uuid),
    );
    diff
}

// ---------------------------------------------------------------------------
// 打印：事件流
// ---------------------------------------------------------------------------

fn event_line(index: usize, rec: &VideoActionStateRecorder, cell_px: u16, analysed: bool) -> String {
    let tail = if analysed {
        format!(
            "  useful_level={} mouse_state={:?}",
            rec.useful_level, rec.mouse_state
        )
    } else {
        String::new()
    };
    match &rec.event {
        Some(Event::Mouse(m)) => {
            let cell = cell_px.max(1);
            format!(
                "#{:<6} t={:>10.3}s  鼠标={:<3} x={:<5} y={:<5} 格子=(列 {:>3}, 行 {:>3}){}",
                index,
                rec.time,
                m.mouse,
                m.x,
                m.y,
                m.x / cell,
                m.y / cell,
                tail
            )
        }
        Some(Event::GameState(g)) => format!(
            "#{:<6} t={:>10.3}s  游戏状态={}{}",
            index, rec.time, g.game_state, tail
        ),
        Some(Event::Board(b)) => format!(
            "#{:<6} t={:>10.3}s  局面事件={} 行={} 列={}{}",
            index, rec.time, b.board, b.row_id, b.column_id, tail
        ),
        Some(Event::Index(i)) => format!(
            "#{:<6} t={:>10.3}s  指标事件={} 值={:?}{}",
            index, rec.time, i.key, event_index_debug(&i.value), tail
        ),
        None => format!("#{:<6} t={:>10.3}s  空事件{}", index, rec.time, tail),
    }
}

fn event_index_debug(value: &ms_toollib::IndexValue) -> String {
    match value {
        ms_toollib::IndexValue::Number(n) => format!("{}", n),
        ms_toollib::IndexValue::String(s) => format!("'{}'", s),
    }
}

fn print_events(video: &EvfVideo, analysed: bool) {
    let events = &video.data.video_action_state_recorder;
    let total = events.len();
    section(&format!("事件流（共 {} 条，仅打印首尾）", total));

    let mut stats: BTreeMap<String, usize> = BTreeMap::new();
    for rec in events {
        let key = match &rec.event {
            Some(Event::Mouse(m)) => format!("鼠标:{}", m.mouse),
            Some(Event::GameState(g)) => format!("状态:{}", g.game_state),
            Some(Event::Board(b)) => format!("局面:{}", b.board),
            Some(Event::Index(i)) => format!("指标:{}", i.key),
            None => "空事件".to_string(),
        };
        *stats.entry(key).or_insert(0) += 1;
    }
    for (key, count) in &stats {
        println!("{}", kv(key, count.to_string()));
    }

    if total == 0 {
        println!("    (事件流为空)");
        return;
    }
    let cell_px = video.data.cell_pixel_size as u16;
    println!();
    let limit = HEAD_EVENTS + TAIL_EVENTS;
    if total <= limit {
        for (i, rec) in events.iter().enumerate() {
            println!("{}", event_line(i, rec, cell_px, analysed));
        }
    } else {
        for (i, rec) in events.iter().take(HEAD_EVENTS).enumerate() {
            println!("{}", event_line(i, rec, cell_px, analysed));
        }
        println!(
            "  ... 中间省略 {} 条事件 ...",
            total - HEAD_EVENTS - TAIL_EVENTS
        );
        for (i, rec) in events.iter().enumerate().skip(total - TAIL_EVENTS) {
            println!("{}", event_line(i, rec, cell_px, analysed));
        }
    }
}

// ---------------------------------------------------------------------------
// 打印：统计与校验
// ---------------------------------------------------------------------------

fn print_stats(
    path: &Path,
    header: &Evf4Header,
    video: &EvfVideo,
    parse_flags: &ParseFlags,
    analyse_result: &Result<(), String>,
    nf_bit_trusted: bool,
) {
    let data = &video.data;
    let file_size = data.raw_data.len();
    section("统计与校验（ms_toollib parse + analyse）");

    println!(
        "{}",
        kv(
            "解析结果",
            format!("成功（EvfVideo::parse，版本 v{}）", video.version)
        )
    );
    match analyse_result {
        Ok(()) => println!("{}", kv("局面推衍 analyse", "成功")),
        Err(msg) => println!(
            "{}",
            kv(
                "局面推衍 analyse",
                format!("失败：{}（以下统计不完整）", msg)
            )
        ),
    }
    println!("{}", kv("can_analyse", data.can_analyse.to_string()));
    let mouse_events = data
        .video_action_state_recorder
        .iter()
        .filter(|r| matches!(r.event, Some(Event::Mouse(_))))
        .count();
    println!(
        "{}",
        kv(
            "事件数",
            format!(
                "{} 条（鼠标事件 {}，其它事件 {}）",
                data.video_action_state_recorder.len(),
                mouse_events,
                data.video_action_state_recorder.len() - mouse_events
            )
        )
    );

    println!();
    println!("    [录像标志]（头部值，parse 阶段）");
    println!("{}", kv("is_completed（扫完）", parse_flags.is_completed.to_string()));
    println!("{}", kv("is_official（正式）", parse_flags.is_official.to_string()));
    println!("{}", kv("is_fair（公平完成）", parse_flags.is_fair.to_string()));
    println!(
        "{}",
        kv(
            "nf（盲扫）",
            match parse_flags.nf {
                Some(v) => format!("Some({}){}", v, if nf_bit_trusted { "，该位可信" } else { "，该位不可信" }),
                None => "None（头部该位不可信，库拒绝按位判定）".to_string(),
            }
        )
    );

    if analyse_result.is_ok() {
        println!();
        println!("    [录像标志]（analyse 后回填的值）");
        println!("{}", kv("is_completed（扫完）", data.is_completed.to_string()));
        println!("{}", kv("is_official（正式）", data.is_official.to_string()));
        println!("{}", kv("is_fair（公平完成）", data.is_fair.to_string()));
        println!(
            "{}",
            kv(
                "nf（盲扫）",
                match data.nf {
                    Some(v) => format!("Some({})", v),
                    None => "None".to_string(),
                }
            )
        );

        let g = &data.game_dynamic_params;
        let vd = &data.video_dynamic_params;
        let st = &data.static_params;
        println!();
        println!("    [时间与操作]");
        println!(
            "{}",
            kv(
                "rtime（真实用时）",
                format!("{} ms = {:.3} s", g.rtime_ms, g.rtime)
            )
        );
        println!(
            "{}",
            kv(
                "left / right / double",
                format!("{} / {} / {}", g.left, g.right, g.double)
            )
        );
        println!("{}", kv("cl（总点击）", format!("{}", g.cl)));
        println!("{}", kv("cl_s（点击/秒）", format!("{:.4}", g.cl_s)));
        println!(
            "{}",
            kv(
                "lce / rce / dce",
                format!("{} / {} / {}", vd.lce, vd.rce, vd.dce)
            )
        );
        println!("{}", kv("ce（有效点击）", vd.ce.to_string()));
        println!("{}", kv("ce_s（有效点击/秒）", format!("{:.4}", vd.ce_s)));
        println!("{}", kv("flag（标雷次数）", g.flag.to_string()));
        println!("{}", kv("left_s（左击/秒）", format!("{:.4}", g.left_s)));
        println!("{}", kv("right_s（右击/秒）", format!("{:.4}", g.right_s)));
        println!(
            "{}",
            kv("double_s（双击/秒）", format!("{:.4}", g.double_s))
        );
        println!(
            "{}",
            kv(
                "path（鼠标总路程，折算 16px/格）",
                format!("{:.4}", g.path)
            )
        );
        println!("{}", kv("c_path（有效点击直线累计）", format!("{:.4}", g.c_path)));
        println!("{}", kv("e_path（有效点击格子欧氏累计）", format!("{:.4}", g.e_path)));
        println!(
            "    注：double_s / path / qg / etime / fps 在库的 analyse 阶段不回填，此处是库中的默认值。"
        );

        println!();
        println!("    [3BV 与效率]");
        println!("{}", kv("bbbv（头部 3BV）", st.bbbv.to_string()));
        println!(
            "{}",
            kv(
                "bbbv_solved（已解决 3BV）",
                format!(
                    "{}（左击 {} + 双击等 {}）",
                    vd.get_bbbv_solved(),
                    vd.bbbv_solved_left,
                    vd.bbbv_solved_chord
                )
            )
        );
        println!("{}", kv("bbbv_s（3BV/秒）", format!("{:.4}", vd.bbbv_s)));
        println!("{}", kv("stnb", format!("{:.4}", vd.stnb)));
        println!("{}", kv("rqp", format!("{:.4}", vd.rqp)));
        println!("{}", kv("ioe", format!("{:.4}", vd.ioe)));
        println!("{}", kv("corr", format!("{:.4}", vd.corr)));
        println!("{}", kv("thrp", format!("{:.4}", vd.thrp)));
        println!("{}", kv("qg", format!("{:.4}", vd.qg)));
        println!("{}", kv("etime", format!("{:.4}", vd.etime)));

        println!();
        println!("    [静态指标]");
        println!(
            "{}",
            kv(
                "op / isl / zini / hzini",
                format!("{} / {} / {} / {}", st.op, st.isl, st.zini, st.hzini)
            )
        );
        println!(
            "{}",
            kv(
                "cell0..cell8",
                format!(
                    "{} {} {} {} {} {} {} {} {}",
                    st.cell0, st.cell1, st.cell2, st.cell3, st.cell4, st.cell5, st.cell6, st.cell7,
                    st.cell8
                )
            )
        );
        println!("{}", kv("fps（鼠标回报率）", st.fps.to_string()));
    }

    println!();
    println!("    [校验项]");

    // 1. 事件时间是否单调不减
    let events = &data.video_action_state_recorder;
    let mut backwards = 0usize;
    let mut last = f64::NEG_INFINITY;
    for rec in events {
        if rec.time < last - 1e-9 {
            backwards += 1;
        }
        last = rec.time;
    }
    if backwards == 0 {
        println!("    [通过] 事件时间单调不减（{} 条事件）", events.len());
    } else {
        println!(
            "    [异常] 事件时间出现 {} 处倒退，文件可能损坏或事件流错位",
            backwards
        );
    }

    // 2. 3BV 一致性
    if analyse_result.is_ok() {
        let solved = data.video_dynamic_params.get_bbbv_solved();
        if solved == data.static_params.bbbv {
            println!(
                "    [通过] 3BV 一致：头部 {}，分析后已解决 {}",
                data.static_params.bbbv, solved
            );
        } else {
            println!(
                "    [异常] 3BV 不一致：头部 {}，分析后已解决 {}",
                data.static_params.bbbv, solved
            );
        }
    }

    // 3. 录像是否有效
    if analyse_result.is_ok() {
        if data.is_completed {
            println!(
                "    [通过] 录像有效：局面推衍到全部打开（analyse 判定为扫完）"
            );
        } else {
            println!(
                "    [异常] 录像未正常结束：analyse 未推衍出扫完状态（可能踩雷、事件缺失或未完成）"
            );
        }
    }

    // 4. 头部自解结果与库字段一致性
    let diff = compare_header_with_library(header, video);
    if diff.is_empty() {
        println!("    [通过] 自解头部字段与库解析字段完全一致");
    } else {
        println!("    [异常] 自解头部字段与库解析字段有 {} 处不一致：", diff.len());
        for d in &diff {
            println!("           - {}", d);
        }
    }

    // 5. 文件结构完整性
    let trailing = file_size.saturating_sub(data.offset);
    if data.offset <= file_size {
        println!(
            "    [通过] 文件结构完整：头部结束于偏移 0x{:04X}，解析结束于 0x{:04X}，文件 {} 字节，尾部剩余 {} 字节",
            header.events_offset, data.offset, file_size, trailing
        );
    } else {
        println!(
            "    [异常] 解析偏移 0x{:04X} 超出文件长度 {} 字节，文件被截断",
            data.offset, file_size
        );
    }

    // 6. 校验和
    print_hex_field("校验和 checksum", &data.checksum);

    // 7. 路径回显，便于确认拖放的是哪个文件
    println!("{}", kv("检查的文件", path.display().to_string()));
}

/// parse 阶段（analyse 之前）读出的头部标志，analyse 会覆盖其中一部分。
struct ParseFlags {
    is_completed: bool,
    is_official: bool,
    is_fair: bool,
    nf: Option<bool>,
}

// ---------------------------------------------------------------------------
// 主流程
// ---------------------------------------------------------------------------

fn run(path: &Path) -> Result<(), ViewerError> {
    let raw = std::fs::read(path).map_err(|e| {
        let msg = match e.kind() {
            std::io::ErrorKind::NotFound => format!("文件不存在：{}", path.display()),
            std::io::ErrorKind::PermissionDenied => {
                format!("没有权限读取文件：{}", path.display())
            }
            _ => format!("读取文件失败：{}（{}）", path.display(), e),
        };
        (msg, 2)
    })?;

    if raw.is_empty() {
        return Err((
            format!("文件为空，不是有效的 EVF v4 录像：{}", path.display()),
            3,
        ));
    }

    let version = raw[0];
    if version != EVF_VERSION {
        let msg = if version < EVF_VERSION {
            format!(
                "这不是 EVF 4 文件：文件首字节（版本号）为 {}，属于 EVF v0.{}，本工具只解析 EVF 4",
                version, version
            )
        } else {
            format!(
                "不支持的文件：文件首字节为 {}，版本号不是 EVF 4（可能不是 EVF 录像，或来自更新的软件）",
                version
            )
        };
        return Err((msg, 4));
    }

    let header = probe_header(&raw)
        .map_err(|msg| (format!("EVF 4 头部解析失败：{}", msg), 5))?;

    let name = path.to_string_lossy().to_string();
    let mut video = <EvfVideo as NewSomeVideo2<Vec<u8>, &str>>::new(raw.clone(), &name);

    match guarded(|| video.parse()) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            return Err((
                format!("解析 EVF 4 内容失败：{}", describe_parse_error(&e)),
                5,
            ))
        }
        Err(panic_msg) => {
            return Err((
                format!(
                    "解析 EVF 4 内容时发生内部异常（文件可能被截断或损坏）：{}",
                    panic_msg
                ),
                5,
            ))
        }
    }

    let parse_flags = ParseFlags {
        is_completed: video.data.is_completed,
        is_official: video.data.is_official,
        is_fair: video.data.is_fair,
        nf: video.data.nf,
    };
    // 库对这批元扫雷版本的 NF 位会置 None（见 evf_video.rs 的 is_nf_bit_untrusted）。
    // 用“库给出的 nf 是否恰好等于头部 bit4”反推该位是否可信，保证与库实现一致。
    let nf_bit = header.summary & 0b0001_0000 != 0;
    let nf_bit_trusted = parse_flags.nf == Some(nf_bit);

    let analyse_result = guarded(|| video.data.analyse());
    let analysed = analyse_result.is_ok();

    print_file_info(path, raw.len(), version);
    print_header(&header, &video, nf_bit_trusted);
    print_events(&video, analysed);
    print_stats(path, &header, &video, &parse_flags, &analyse_result, nf_bit_trusted);

    println!();
    let _ = std::io::stdout().flush();
    Ok(())
}

fn print_usage() {
    println!("EVF 4 查看器（evf4_viewer）");
    println!();
    println!("用法：");
    println!("  evf4_viewer.exe <文件路径.evf>");
    println!();
    println!("也可以直接把 .evf 文件拖到 evf4_viewer.exe 图标上运行。");
}

fn main() -> ExitCode {
    set_console_utf8();
    install_panic_hook();

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        pause_before_exit();
        return ExitCode::from(1);
    }
    if args.len() > 2 {
        println!(
            "提示：一次拖入了 {} 个文件，只处理第一个：{}",
            args.len() - 1,
            args[1]
        );
    }

    let path = Path::new(&args[1]);
    let code = match run(path) {
        Ok(()) => 0u8,
        Err((msg, code)) => {
            let _ = std::io::stdout().flush();
            eprintln!();
            eprintln!("[错误] {}", msg);
            let _ = std::io::stderr().flush();
            code
        }
    };
    pause_before_exit();
    ExitCode::from(code)
}
