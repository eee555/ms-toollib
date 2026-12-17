//! 录像格式识别：先看文件头特征，认不出来才按扩展名兜底。
//!
//! 解析不在这里做。各格式都交给 ms_toollib 的 EvfVideo / RmvVideo / AvfVideo / MvfVideo，
//! 解析结果统一是 `BaseVideo`，因此输出由 main.rs 里的一套逻辑处理，不按格式分叉。

use std::path::Path;

/// 支持的录像格式。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VideoFormat {
    Evf4,
    Rmv,
    Avf,
    Mvf,
}

impl VideoFormat {
    /// 简短名称，用于行内说明。
    pub fn short(self) -> &'static str {
        match self {
            VideoFormat::Evf4 => "EVF",
            VideoFormat::Rmv => "RMV",
            VideoFormat::Avf => "AVF",
            VideoFormat::Mvf => "MVF",
        }
    }

    /// 完整名称。
    pub fn label(self) -> &'static str {
        match self {
            VideoFormat::Evf4 => "EVF 4（元扫雷）",
            VideoFormat::Rmv => "RMV（Vienna MineSweeper）",
            VideoFormat::Avf => "AVF（Minesweeper Arbiter）",
            VideoFormat::Mvf => "MVF（Minesweeper Clone）",
        }
    }

    /// 库中对应的解析器类型名，用于标注字段来源。
    pub fn parser_name(self) -> &'static str {
        match self {
            VideoFormat::Evf4 => "EvfVideo",
            VideoFormat::Rmv => "RmvVideo",
            VideoFormat::Avf => "AvfVideo",
            VideoFormat::Mvf => "MvfVideo",
        }
    }

    fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            "evf" => Some(VideoFormat::Evf4),
            "rmv" => Some(VideoFormat::Rmv),
            "avf" => Some(VideoFormat::Avf),
            "mvf" => Some(VideoFormat::Mvf),
            _ => None,
        }
    }
}

/// 格式识别的结果。
pub struct Detected {
    pub format: VideoFormat,
    /// 识别依据，打印在“文件信息”里。
    pub basis: String,
    pub extension_format: Option<VideoFormat>,
}

impl Detected {
    /// 文件头判定与扩展名不一致时给出提示；一致或没有扩展名时返回 None。
    pub fn conflict_note(&self) -> Option<String> {
        match self.extension_format {
            Some(ext) if ext != self.format => Some(format!(
                "扩展名对应 {}，文件头判定为 {}，已按文件头解析",
                ext.short(),
                self.format.short()
            )),
            _ => None,
        }
    }
}

/// 先按文件头特征识别，认不出来时才按扩展名兜底。
pub fn detect(raw: &[u8], path: &Path) -> Result<Detected, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    let extension_format = extension.as_deref().and_then(VideoFormat::from_extension);

    if let Some((format, basis)) = detect_by_header(raw) {
        return Ok(Detected {
            format,
            basis,
            extension_format,
        });
    }

    match extension_format {
        Some(format) => Ok(Detected {
            format,
            basis: format!(
                "扩展名：.{}（文件头没有可识别的格式特征）",
                extension.as_deref().unwrap_or("")
            ),
            extension_format,
        }),
        None => Err(format!(
            "无法识别录像格式：文件头没有可识别的格式特征，扩展名也不是 .evf/.rmv/.avf/.mvf（{}）",
            path.display()
        )),
    }
}

fn detect_by_header(raw: &[u8]) -> Option<(VideoFormat, String)> {
    // RMV：文件以 "*rmv" 开头，随后是大端 u16 的容器版本号。
    if raw.len() >= 4 && &raw[0..4] == b"*rmv" {
        let version = if raw.len() >= 6 {
            u16::from_be_bytes([raw[4], raw[5]])
        } else {
            0
        };
        return Some((
            VideoFormat::Rmv,
            format!(
                "文件头：前 4 字节为 \"*rmv\"，容器版本 {}（大端 u16）",
                version
            ),
        ));
    }

    // MVF：Clone 录像以 0x11 0x4D 开头；0.97 的一个修改版以 0x00 0x00 开头。
    if raw.len() >= 2 && raw[0] == 0x11 && raw[1] == 0x4D {
        return Some((
            VideoFormat::Mvf,
            "文件头：前 2 字节为 11 4D（Minesweeper Clone 录像标记）".to_string(),
        ));
    }
    if raw.len() >= 2 && raw[0] == 0x00 && raw[1] == 0x00 {
        return Some((
            VideoFormat::Mvf,
            "文件头：前 2 字节为 00 00（Clone 0.97 的未知修改版）".to_string(),
        ));
    }

    // EVF：首字节就是格式版本号（0~4）。
    if !raw.is_empty() && (1..=4).contains(&raw[0]) {
        return Some((
            VideoFormat::Evf4,
            format!("文件头：首字节为格式版本号 {}（EVF 录像）", raw[0]),
        ));
    }

    // AVF：没有魔数，首字节是 Arbiter 次版本号（0.46 写作 46），偏移 0x05 是难度字节。
    if raw.len() > 5 && (40..=99).contains(&raw[0]) && (3..=6).contains(&raw[5]) {
        return Some((
            VideoFormat::Avf,
            format!(
                "文件头：首字节为 Arbiter 次版本号 {}（即 0.{}），偏移 0x05 的难度字节为 {}",
                raw[0], raw[0], raw[5]
            ),
        ));
    }

    None
}
