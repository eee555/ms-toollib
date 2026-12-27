use ms::videos::ValidityReport as CoreValidityReport;
use wasm_bindgen::prelude::*;

/// 录像审核的详细判定结果，由各录像类的 `is_valid_report()` 返回。
/// - `verdict`：结论整数码，与 `is_valid()` 的返回值恒一致（0=通过、1=不通过、3=可疑）。
/// - `reason` / `reason_code`：首要原因（按 `is_valid()` 原短路顺序的第一个命中）。
/// - `details`：全部命中原因的名称列表，按检查顺序排列，供人工复核。
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone)]
pub struct ValidityReport {
    core: CoreValidityReport,
}

impl ValidityReport {
    pub(crate) fn from_core(core: CoreValidityReport) -> Self {
        ValidityReport { core }
    }
}

#[wasm_bindgen]
impl ValidityReport {
    /// 结论整数码：0=通过、1=不通过、3=可疑（需人工复核）。与 `is_valid()` 恒一致。
    #[wasm_bindgen(getter = verdict)]
    pub fn get_verdict(&self) -> u8 {
        self.core.verdict.as_u8()
    }

    /// 首要原因的名称；全部通过时为 `undefined`。
    #[wasm_bindgen(getter = reason)]
    pub fn get_reason(&self) -> Option<String> {
        self.core.reason.as_ref().map(|r| r.name().to_string())
    }

    /// 首要原因的整数码；全部通过时为 `undefined`。
    #[wasm_bindgen(getter = reason_code)]
    pub fn get_reason_code(&self) -> Option<u8> {
        self.core.reason.as_ref().map(|r| r.code())
    }

    /// 全部命中原因的名称列表，按检查顺序（优先级）排列。
    #[wasm_bindgen(getter = details)]
    pub fn get_details(&self) -> Vec<String> {
        self.core
            .details
            .iter()
            .map(|r| r.name().to_string())
            .collect()
    }
}
