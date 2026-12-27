// 录像审核报告（is_valid_report）示例。
//
// 运行方式（在仓库根目录）：
//   node demos/nodejs/validity_report.mjs
//
// 本示例直接加载 wasm/pkg 的 bundler 产物；浏览器工程（webpack / Vue）中
// 只需在 package.json 声明 "ms-toollib": "file:../../wasm/pkg"，
// 再 import { EvfVideo, RmvVideo, AvfVideo, MvfVideo } from "ms-toollib" 即可。

import * as ms from '../../wasm/pkg/ms_toollib.js';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const testDir = path.join(root, 'test_files');

const cases = [
  ['b_5_3.796_3BV=3_3BVs=0.790_王嘉宁(元3.1.9_v3).evf', 'EvfVideo'],
  ['b_0_504.985_10_0.020_匿_fake(wait_500_secs_元3.2.1_in_test_v4).evf', 'EvfVideo'],
  ['Exp 100.17s - 3BV 131 - # 2051 Huang Qi (2008-06-07).mvf', 'MvfVideo'],
  ['1090-Time-FL-30x16-32.950-102-3.192-20090929.avf', 'AvfVideo'],
];

for (const [name, ctorName] of cases) {
  const file = path.join(testDir, name);
  const video = new ms[ctorName](fs.readFileSync(file), file);
  try {
    video.parse();
    video.analyse();
    const report = video.is_valid_report();
    console.log(`--- ${name} ---`);
    console.log('software:', video.software);
    console.log('is_valid():', video.is_valid(), '| report.verdict:', report.verdict);
    console.log('reason:', report.reason, '| reason_code:', report.reason_code);
    console.log('details:', report.details.length ? report.details.join(', ') : '(无)');
    if (report.verdict !== video.is_valid()) {
      throw new Error('report.verdict 与 is_valid() 不一致');
    }
  } finally {
    video.free();
  }
}
