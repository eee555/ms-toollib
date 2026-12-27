"""列式鼠标事件接口与原有 events 的用法对照。

运行：python demos/python/click_events.py
"""
import time
from pathlib import Path
import ms_toollib as ms

file_path = (
    Path(__file__).resolve().parents[2]
    / "test_files"
    / "HI-SCORE Exp_49.25_3BV=127_3BVs=2.57_Wang Jianing G01825.avf"
)

v = ms.AvfVideo(str(file_path))
v.parse()
v.analyse()

t0 = time.perf_counter()
events = v.events
t1 = time.perf_counter()
print(f"events: {len(events)} 条, {t1 - t0:.4f}s")

t0 = time.perf_counter()
times, mouses, xs, ys, useful_levels, mouse_states = v.click_events()
t1 = time.perf_counter()
print(f"click_events: {len(times)} 条, {t1 - t0:.4f}s")

t0 = time.perf_counter()
m_times, m_mouses, m_xs, m_ys, m_levels, m_states = v.mouse_events()
t1 = time.perf_counter()
print(f"mouse_events: {len(m_times)} 条, {t1 - t0:.4f}s")

prior, nxt = v.click_board_mapping()
boards = v.game_board_stream
print(f"game_board_stream: {len(boards)} 个局面, 映射 {len(prior)} 条")
assert len(prior) == len(nxt) == len(times)
assert all(0 <= p < len(boards) and 0 <= n < len(boards) for p, n in zip(prior, nxt))
assert len(m_times) == len(events)
assert sum(1 for m in m_mouses if m != "mv") == len(times)

print("analyse_for_features 前 poss 非空的局面数:", sum(1 for b in boards if b.poss))
v.analyse_for_features(["high_risk_guess"])
boards = v.game_board_stream
print("analyse_for_features 后 poss 非空的局面数:", sum(1 for b in boards if b.poss))

for i in range(min(5, len(times))):
    print(times[i], mouses[i], xs[i], ys[i], useful_levels[i], mouse_states[i],
          "board:", prior[i], "->", nxt[i])
