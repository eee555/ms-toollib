"""录像审核报告（is_valid_report）示例。

运行方式：安装 ms_toollib 后，在任意目录执行：
    python demos/python/validity_report.py
"""

from pathlib import Path

import ms_toollib as ms

test_dir = Path(__file__).resolve().parents[2] / "test_files"

cases = [
    ("b_5_3.796_3BV=3_3BVs=0.790_王嘉宁(元3.1.9_v3).evf", ms.EvfVideo),
    ("b_0_504.985_10_0.020_匿_fake(wait_500_secs_元3.2.1_in_test_v4).evf", ms.EvfVideo),
    ("Exp 100.17s - 3BV 131 - # 2051 Huang Qi (2008-06-07).mvf", ms.MvfVideo),
    ("1090-Time-FL-30x16-32.950-102-3.192-20090929.avf", ms.AvfVideo),
]

for name, video_cls in cases:
    video = video_cls(str(test_dir / name))
    video.parse()
    video.analyse()
    report = video.is_valid_report()
    print(f"--- {name} ---")
    print("software:", video.software)
    print("is_valid():", video.is_valid(), "| report.verdict:", report.verdict)
    print("reason:", report.reason, "| reason_code:", report.reason_code)
    print("details:", ", ".join(report.details) if report.details else "(无)")
    assert report.verdict == video.is_valid(), "report.verdict 与 is_valid() 不一致"
