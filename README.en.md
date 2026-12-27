# ms_toollib & EVF Format

[![ms_toollib](https://img.shields.io/badge/ms_toollib-v1.5.10-brightgreen.svg)](https://github.com/eee555/ms_toollib)
[![crates.io](https://img.shields.io/crates/v/ms_toollib)](https://crates.io/crates/ms_toollib)
[![npm](https://img.shields.io/npm/v/ms-toollib)](https://www.npmjs.com/package/ms-toollib)
[![PyPI](https://img.shields.io/pypi/v/ms-toollib)](https://pypi.org/project/ms-toollib/)

Minesweeper algorithm toolkit — cross-platform, multi-language bindings.

API docs: [docs.rs/ms_toollib](https://docs.rs/ms_toollib)

---

## Architecture

```
base/              — Core algorithms (pure Rust)
  ├── c/           — C FFI (MSVC)
  ├── java/        — Java JNI (JDK ≥ 21)
  ├── wasm/        — WASM bindings (wasm-pack → npm)
  └── python_package/ — Python bindings (maturin → PyPI)
```

Each binding compiles `base/` into a native library for the target language, zero runtime overhead.

---

## Quick Start

### Rust

```toml
[dependencies]
ms_toollib = "1.5"
```

```rust
use ms_toollib::{laymine, cal_bbbv};

let board = laymine(16, 30, 99, 0, 0);
println!("3BV: {}", cal_bbbv(&board));
```

### Python

```bash
pip install ms-toollib
```

```python
from ms_toollib import laymine, cal_bbbv

board = laymine(16, 30, 99)
print("3BV:", cal_bbbv(board))
```

### JavaScript / TypeScript (bundler)

```bash
npm install ms-toollib
```

```js
import { laymine, calBBBV } from "ms-toollib";

const board = laymine(16, 30, 99, 0, 0);
console.log("3BV:", calBBBV(board));
```

### Node.js

```bash
npm install ms-toollib@alpha
```

### C (Windows, MSVC)

```bash
cd c && cargo build --release
# See demos/c/
```

### C++ (Linux, CMake + Corrosion)

```bash
cd c++ && cmake -B build . && make -C build -j4
```

```cpp
#include "cxxbridge_code/src/lib.rs.h"

int main() {
    rust::Box<AvfVideo> v = new_AvfVideo("replay.avf");
    v->parse();
    v->analyse();
    std::cout << "player: " << v->get_player() << std::endl;
    std::cout << "3BV: " << v->get_bbbv() << std::endl;
}
```

### Julia (via Python bindings)

```bash
pip install ms-toollib
```

```julia
using PyCall
ms = @pyimport ms_toollib

board = ms.laymine(16, 30, 99)
println("3BV: ", ms.cal_bbbv(board))

v = ms.AvfVideo("replay.avf")
v.parse()
v.analyse()
println(v.player_identifier)
```

```bash
julia demos/julia/callms_toollib.jl
```

### Java (JDK ≥ 21)

```bash
cd java && build.bat "C:\Path\to\jdk-21"
```

```java
import ms_toollib.*;

var board = MsToollib.laymine(16, 30, 99, 0, 0);
System.out.println("3BV: " + MsToollib.cal3BV(board));

try (var video = new EvfVideo("replay.evf")) {
    video.parse();
    var data = video.getData();
    System.out.println(data.getPlayer() + " " + data.getRtime());
}
```

---

## Versions

| Platform | Latest | Channel |
|----------|--------|---------|
| Rust crate | 1.5.16 | [crates.io](https://crates.io/crates/ms_toollib) |
| Python | 1.6.10 | `pip install ms-toollib` |
| WASM (bundler) | 1.6.10 | `npm install ms-toollib` |
| WASM (Node.js) | 1.5.16-alpha | `npm install ms-toollib@alpha` |
| C | 0.2.0 | source build |
| C++ | 0.2.0 | source build (Corrosion + CXX) |
| Java | 1.5.10 | source build (JNI) |

### Python supported platforms

Python >= 3.8, <= 3.13:
- Windows: x86, x64
- Linux: x86, x86_64, aarch64
- macOS: x86_64, aarch64

---

## Features

| Feature | Description |
|---------|-------------|
| **laymine** | No-guess mine placement (filter + adjust) |
| **Metrics** | 3BV, ZiNi, ISL, OP, optimal clicks |
| **Probability** | Per-cell mine probability on any game state |
| **State machine** | Step-by-step board simulation |
| **Video parsing** | AVF, EVF, MVF, RMV replay format support |
| **OCR** | Image → board state (`rs` or `py` feature) |
| **Analysis** | Efficiency, pluck, jump detection |

`optimal clicks` is defined by doms (Deterministically Optimal Minesweeper Solver): the length of
the shortest click sequence that clears a board when all mine positions are known. The API is
`cal_optimal_clicks`, corresponding to the `optimal_clicks` field of
[qqwref/doms](https://github.com/qqwref/doms).

### Pluck-related metrics

`analyse_for_features(["pluck"])` computes all metrics below together. They accumulate along
the replay using the existing first-effective-left-click exemption and pre-action single-cell
or joint chord safety probabilities.

Let `L_i` be cumulative safety after action `i`, with `L_0 = 1`, `ΔB_i` the newly solved BV,
and `Δt_i` the time elapsed since the previous event:

| Property | Definition |
|----------|------------|
| `pluck` | `-log10(L_i)`, retaining existing failure markers |
| `luck` | `10^(-pluck)` |
| `expected_bbbv_solved_per_attempt` | `Σ L_i × ΔB_i` |
| `expected_bbbv_solved_per_win` | Accumulated weighted BV divided by current `L_i` |
| `expected_time_per_attempt` | `Σ L_(i-1) × Δt_i`, in seconds |
| `expected_time_per_win` | Accumulated weighted time divided by current `L_i`, in seconds |

`per_attempt` denotes an expectation for one attempt; `per_win` denotes the expected cumulative amount per win.

Time is paid before the action's risk; BV is credited afterward. Moves, waits, and guesses
that solve no BV still affect time/risk. Multiple BV solved together contribute their full count.
Pre-game time is excluded. A fatal action follows existing pluck semantics: luck becomes 0,
both `per_win` values become positive infinity, and accumulated weighted work/time are retained.
Normalized values accumulate directly to avoid dividing an underflowed Luck.

Python and JavaScript expose read-only properties; Rust exposes `get_<property>()` methods.
Playback uses event snapshots and continues time accumulation between events at the current Luck.
Before feature analysis these values are NaN. After a game finishes, reading any metric computes
and caches the entire result on demand. Reset and reanalysis invalidate the cache.
`KeyDynamicParams` also exposes these values at each event's timestamp.

---

## Build Dependencies

| Target | Runtime | Build tooling |
|--------|---------|---------------|
| Rust | none | `rustup` + `cargo` |
| Python | none | `maturin` (pip) |
| WASM | none | `wasm-pack` (cargo install) |
| C (Windows) | none | MSVC (VS 2022) + `cargo` |
| Java | none | JDK ≥ 21 (with `jni.h`) + MSVC + `cargo` |

Pre-built wheels are available for Python, JS, and WASM.

---

## Layout

```
├── base/              # Core library (features: rs, py, js)
│   ├── src/algorithms/   # Solving, probability, OCR
│   ├── src/videos/       # Replay parsers + state machine
│   └── tests/
├── c/                 # C FFI (staticlib)
│   ├── include/ms_toollib/  # Public C headers
│   ├── src/lib.rs          # extern "C" bridge
│   └── tests/
├── c++/               # C++ (CMake, Linux)
├── java/              # Java JNI
│   ├── src/main/java/ms_toollib/  # Java classes
│   └── src/main/c/jni_wrapper.c   # JNI glue
├── wasm/              # WASM (wasm-bindgen)
├── python_package/    # Python (pyo3 / maturin)
├── demos/             # Examples per language
└── test_files/        # Sample replay files
```

---

## Development

```bash
git clone https://github.com/eee555/ms_toollib.git
cd base

cargo test --features rs

cd ../c && cargo build --release
```

See [CONTRIBUTING.md](./CONTRIBUTING.md).

---

## Projects Using ms_toollib

- [Metasweeper](https://github.com/eee555/Metasweeper) — No-guess minesweeper for Windows
- [Saolei Website](https://github.com/eee555/saolei_website) — Open-source leaderboard site
- [Puzzle Minesweeper](https://apps.apple.com/cn/app/益智扫雷/id6748243595?uo=4) — No-guess minesweeper on App Store

---

## License

MIT
