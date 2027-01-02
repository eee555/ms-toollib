/// 一个已登记的录像软件版本。
///
/// 发布新版本时只需在 [`SOFTWARE_RULES`] 中加一行，
/// [`valid_time_period`]、[`BaseVideo::is_valid`]、[`BaseVideo::is_valid_report`]、
/// [`is_legacy_outside_press_version`] 与 [`is_nf_bit_untrusted_software`] 都从这张表读取，
/// 不再各自维护一份版本名单。
#[derive(Debug, Clone, Copy)]
pub struct SoftwareRule {
    /// 录像中的 `software` 字段，精确匹配（软件名 + 版本号）。
    pub software: &'static str,
    /// 合法时间段的起止，单位秒，UTC。
    pub period: (u64, u64),
    /// 允许的游戏模式；空切片表示只追溯来源，不做校验和、公平性与模式检查。
    pub allowed_modes: &'static [u16],
    /// 是否受“局面外 4 像素边框按下被记录”bug 影响。
    pub legacy_outside_press: bool,
    /// EVF 头部 NF 位是否不可信。
    pub nf_bit_untrusted: bool,
}

/// 全部已登记的录像软件版本。新增版本只在这里加一行。
///
/// Arbiter 的取值依据官方开发帖 https://minesweepergame.com/forum/viewtopic.php?t=82 还原的发布历史。
/// 起点 = 该版本发布日期：发布前不可能存在由该版本生成的录像。
/// 终点 = 下一个新版本发布日 + 1 年：旧版本被新版本取代满一年后失效；末版 0.52.3 无后继，取“永久”。
///   这条“一年失效”的时效规则由本库维护者确定，论坛和排行榜都没有同类明文记载。公开资料只提供两点：
///   1. 各版本的发布日期，来自 t=82 的回帖时间与附件名（arbiter_0_XX_X.zip）；
///   2. 世界排行榜从未封禁任何 Arbiter 版本：https://minesweepergame.com/ranking-rules.php 至今仍把
///      Arbiter 0.52.3 列为官方版本，https://minesweepergame.com/clone-cheats.php 也没有 Arbiter 的封禁条目。
///   因此这里的“失效”只是版本更替后的时效，不是封禁；0.49.3 之前的 PRNG 多实例漏洞、0.50.1 被公开的内存
///   读取器针对，也只会加重人工复核（自 2012-12 起新纪录均须 3 名管理员审核，见 t=82 的 p1709）。
/// 跳号版本（0.49.1、0.49.2、0.52.1）在论坛里没有任何发布记录，按不存在处理，即 0.48.5 以 0.49.3
/// 为后继、0.50.1 以有明确发布日期的 0.52 为后继；0.49.5 有发布日期（2012-06-01），作为 0.49.4 的后继计入。
/// 0.51 已见于实际录像，但发布日期暂无可靠资料，先按占位起点处理。
/// 日期均取当日 00:00:00 UTC，只精确到日：论坛帖本身只记载到日。
pub const SOFTWARE_RULES: &[SoftwareRule] = &[
    // 起点：发布日期未见于论坛帖（0.46 系早于 0.47 debug 4 的 2009-09-28），保守取 0
    // 终点：后继 0.47 final 于 2009-11-09 发布，`arbiter_0_47.zip`，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.46.2",
        period: (0, 1289260800),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2009-09-28 发布 0.47 debug 4（`arbiter_0_47.zip`），2009-11-09 发布 0.47 final；
    // 终点：后继 0.48.5 于 2010-11-22 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.47",
        period: (1254096000, 1321920000),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2010-11-22 发布（arbiter_0_48_5.zip，https://minesweepergame.com/forum/viewtopic.php?t=82&start=25）
    // 终点：后继 0.49.3 于 2012-03-15 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.48.5",
        period: (1290384000, 1363305600),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2012-03-15 发布（arbiter_0_49_3.zip，同上；安全更新，修复 PRNG 多实例漏洞）
    // 终点：后继 0.49.4 于 2012-04-16 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.49.3",
        period: (1331769600, 1363305600),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2012-04-16 发布（https://minesweepergame.com/forum/viewtopic.php?p=1245#p1245）
    // 终点：后继 0.49.5 于 2012-06-01 发布（arbiter_0_49_5.zip，p1326），满一年后失效
    SoftwareRule {
        software: "Arbiter 0.49.4",
        period: (1334534400, 1366070400),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 无发布记录链接，据说是 2012-06-01 发布。已知存在此版本录像。
    // 终点：后继 2013-03-30 发布，满一年后失效。
    SoftwareRule {
        software: "Arbiter 0.49.5",
        period: (1338505200, 1396137600),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2013-03-30 发布（https://minesweepergame.com/forum/viewtopic.php?p=1636#p1636）
    // 终点：后继 0.50.1 于 2013-10-01 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.49.6",
        period: (1364601600, 1412121600),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2013-10-01 发布（https://minesweepergame.com/forum/viewtopic.php?p=1747#p1747）
    // 2013-10-23 起被公开的内存读取器针对，但这只加重复核，不改变时效
    // 终点：后继 0.52 于 2013-12-09 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.50.1",
        period: (1380585600, 1418083200),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 发布日期暂无可靠资料，按占位规则从 0 开始
    // 终点：后继 0.52 于 2013-12-09 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.51",
        period: (0, 1418083200),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2013-12-09 发布（https://minesweepergame.com/forum/viewtopic.php?p=1773#p1773）
    // 终点：后继 0.52.2 于 2013-12-28 发布，满一年后失效，即只有约 19 天的新版本空窗
    SoftwareRule {
        software: "Arbiter 0.52",
        period: (1386547200, 1419724800),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2013-12-28 发布（https://minesweepergame.com/forum/viewtopic.php?p=1782#p1782）
    // 终点：后继 0.52.3 于 2014-06-12 发布，满一年后失效
    SoftwareRule {
        software: "Arbiter 0.52.2",
        period: (1388188800, 1434067200),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2014-06-12 发布（https://minesweepergame.com/forum/viewtopic.php?p=1888#p1888）
    // 终点：此后 11 年无新版本发布，也没有后继，按永久处理
    SoftwareRule {
        software: "Arbiter 0.52.3",
        period: (1402531200, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // Minesweeper Clone于2013-06-30后被扫雷网禁用；起始日期待考，仍按0处理
    // 参考：https://m.baike.com/wiki/Minesweeper%20Arbiter/9085870
    // 终点：北京时间2013-07-01 00:00:00前一秒，此后的Clone录像不再被承认
    SoftwareRule {
        software: "Minesweeper Clone 0.97 beta",
        period: (0, 1372607999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Minesweeper Clone 2007 release 1",
        period: (0, 1372607999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Minesweeper Clone 2007 release 2",
        period: (0, 1372607999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2023-04-24 00:00:00 前，发现影响公平性的漏洞失效
    SoftwareRule {
        software: "Viennasweeper",
        period: (0, 1682265600),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // Vienna各版本时间范围待定，先按相同范围占位，待手动调整
    SoftwareRule {
        software: "Vienna Minesweeper - Home Edition - Release 2.2",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Home Edition - Release 3.0H",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Home Edition - Release 3.0.2H",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Scoreganizer Client Edition - Release 3.0C",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Scoreganizer Client Edition - Release 3.0.2C",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Release 4.0.0",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Release 5.0.0a2",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Release 5.0.0b1",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    SoftwareRule {
        software: "Vienna Minesweeper - Release 5.0.0b4",
        period: (0, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2024-07-26 00:00:00 发布，2026-03-03 00:00:00发现影响公平性的漏洞失效
    // 3.2.2 之前受“局面外 4 像素边框按下被记录”bug 影响
    SoftwareRule {
        software: "元3.1.9",
        period: (1721836800, 1772467200),
        allowed_modes: &[0, 5],
        legacy_outside_press: true,
        nf_bit_untrusted: true,
    },
    // 2024-09-10 00:00:00 发布，2026-03-03 00:00:00发现影响公平性的漏洞失效
    SoftwareRule {
        software: "元3.1.11",
        period: (1725811200, 1772467200),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: true,
        nf_bit_untrusted: true,
    },
    // 2024-11-21 00:00:00 发布，2026-03-03 00:00:00发现影响公平性的漏洞失效
    SoftwareRule {
        software: "元3.2.0",
        period: (1732118400, 1772467200),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: true,
        nf_bit_untrusted: true,
    },
    // 2025-11-22 00:00:00 发布，2026-03-03 00:00:00发现影响公平性的漏洞失效
    SoftwareRule {
        software: "元3.2.1",
        period: (1763740800, 1772467200),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: true,
        nf_bit_untrusted: true,
    },
    // 2026-03-03 00:00:00 发布
    SoftwareRule {
        software: "元3.2.2",
        period: (1772467200, 4102415999),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: false,
        nf_bit_untrusted: true,
    },
    // 2026-06-25 00:00:00 发布
    SoftwareRule {
        software: "元3.3.1",
        period: (1782316800, 4102415999),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: false,
        nf_bit_untrusted: true,
    },
    // 2026-07-07 00:00:00 发布
    SoftwareRule {
        software: "元3.3.2",
        period: (1783353600, 4102415999),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: false,
        nf_bit_untrusted: true,
    },
    // 2026-07-10 00:00:00 发布
    SoftwareRule {
        software: "元3.3.3",
        period: (1783612800, 4102415999),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: false,
        nf_bit_untrusted: true,
    },
    // 2026-08-11 00:00:00 发布
    SoftwareRule {
        software: "元3.3.4",
        period: (1786377600, 4102415999),
        allowed_modes: &[0, 5, 6, 10],
        legacy_outside_press: false,
        nf_bit_untrusted: true,
    },
    // 2026-12-11 22:12:42 UTC 打包，2026-12-24 00:00:00 UTC 失效
    SoftwareRule {
        software: "Vibiter 0.1.1",
        period: (1797027162, 1798070400),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-13 18:47:12 UTC 打包，2026-12-24 00:00:00 UTC 失效
    SoftwareRule {
        software: "Vibiter 0.2.0",
        period: (1797187632, 1798070400),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-14 11:24:00 UTC 打包，2026-12-24 00:00:00 UTC 失效
    SoftwareRule {
        software: "Vibiter 0.2.1",
        period: (1797247440, 1798070400),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-16 18:22:39 UTC 打包，2027-01-03 00:00:00 UTC 失效（0.3.0 发布两周后）
    SoftwareRule {
        software: "Vibiter 0.2.2",
        period: (1797445359, 1798934400),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-20 09:53:03 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.3.0",
        period: (1797760383, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-20 12:05:56 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.3.1",
        period: (1797768356, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-23 12:55:51 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.5.0",
        period: (1798030551, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-25 12:24:56 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.5.1",
        period: (1798201496, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-29 13:04:54 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.6.0",
        period: (1798549494, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-30 15:23:59 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.6.1",
        period: (1798644239, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2026-12-31 15:54:12 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.6.2",
        period: (1798732452, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
    // 2027-01-01 22:15:14 UTC 打包
    SoftwareRule {
        software: "Vibiter 0.6.3",
        period: (1798841714, 4102415999),
        allowed_modes: &[0],
        legacy_outside_press: false,
        nf_bit_untrusted: false,
    },
];

/// 按 `software` 精确查找已登记的软件规则。
pub fn software_rule(software: &str) -> Option<&'static SoftwareRule> {
    SOFTWARE_RULES.iter().find(|rule| rule.software == software)
}

/// 判断软件版本是否属于受“局面外 4 像素边框按下被记录”bug 影响的旧版元扫雷。
///
/// 元扫雷 3.2.2 之前，`mineLabel` 在局面四周留有 4 像素边框，在边框上按下鼠标会被
/// 记录为一次局面外的 `lc`；随后在局面内松开时，旧版状态机会把它当成一次真实左击。
/// 3.2.2 起移除了该边框，新的状态机也不再把局面外 `lc` 当作左击的前置状态。为保持
/// 向后兼容，解析受影响的旧版录像时须按旧规则推衍。名单见 [`SOFTWARE_RULES`]。
pub fn is_legacy_outside_press_version(software: &str) -> bool {
    software_rule(software).is_some_and(|rule| rule.legacy_outside_press)
}

/// 判断元扫雷该版本的 EVF 头部 NF 位是否不可信。
///
/// 这批版本把 NF 位写成 `rce == 0`，无法区分“真盲扫”和“只标过错误旗子”，
/// 因此解析阶段不能据此判定。仅按 `software` 精确匹配；其它软件
/// （包括第三方原生录制的 EVF v3/v4）的 NF 位仍按头部读取。名单见 [`SOFTWARE_RULES`]。
pub fn is_nf_bit_untrusted_software(software: &str) -> bool {
    software_rule(software).is_some_and(|rule| rule.nf_bit_untrusted)
}

/// 软件的合法时间范围。单位为秒。不同软件版本的合法时间段可能不同，暂无资料时先统一占位，待手动调整。
pub fn valid_time_period(software: &str) -> Result<(String, String), String> {
    match software_rule(software) {
        Some(rule) => Ok((rule.period.0.to_string(), rule.period.1.to_string())),
        None => Err(String::from("Unknown software: ") + software),
    }
}
