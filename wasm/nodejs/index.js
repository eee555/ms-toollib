// npm test运行此文件
const { log } = require("console");
const ms = require("../pkg/ms_toollib.js");
const fs = require("fs/promises");

async function main() {
  let b = ms.laymine_solvable(16, 30, 99, 0, 0, 100000);
  console.log(`该无猜局面的3BV为：${ms.cal_bbbv(b[0])}`);
  const data = await fs.readFile(
    "../../test_files/HI-SCORE Exp_49.25_3BV=127_3BVs=2.57_Wang Jianing G01825.avf"
  );

  // Buffer -> Uint8Array（零拷贝视图）
  const video_data = new Uint8Array(data);

  const video = new ms.AvfVideo(
    video_data,
    "HI-SCORE Exp_49.25_3BV=127_3BVs=2.57_Wang Jianing G01825.avf"
  );

  video.parse();
  video.analyse();

  console.log(video.cell3);

  video.current_time = 999.0;

  console.log(video.bbbv_s);
  console.log(video.double_s);

  verifyNf(video);
}

function assertEqual(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(`${label}：期望 ${String(expected)}，实际 ${String(actual)}`);
  }
  console.log(`PASS ${label}：${String(actual)}`);
}

// nf（是否盲扫）只读属性验证
function verifyNf(video) {
  // 录像对象：nf 由 analyse 回填，是布尔值
  assertEqual(typeof video.nf, "boolean", "AvfVideo.nf 是布尔值");
  const nfBefore = video.nf;
  video.nf = !nfBefore;
  assertEqual(video.nf, nfBefore, "录像对象赋值无效，nf 未改变");

  const board = ms.laymine_solvable(9, 9, 10, 0, 0, 8000)[0];
  const bv = new ms.BaseVideo(board, 16);
  // 与 Python 端一致：开局还没标过旗，按盲扫开始
  assertEqual(bv.nf, true, "BaseVideo 初始 nf 为 true");

  // 找一格不是雷的位置，左键开格进入 Playing
  let safe = null;
  for (let i = 0; i < board.length && safe === null; i++) {
    for (let j = 0; j < board[0].length; j++) {
      if (board[i][j] !== -1) {
        safe = [i, j];
        break;
      }
    }
  }
  bv.step("lc", safe[0] * 16 + 8, safe[1] * 16 + 8);
  bv.step("lr", safe[0] * 16 + 8, safe[1] * 16 + 8);
  assertEqual(bv.nf, true, "首个左击后仍为盲扫");

  // 标一颗雷，nf 立即变 false
  let mine = null;
  for (let i = 0; i < board.length && mine === null; i++) {
    for (let j = 0; j < board[0].length; j++) {
      if (board[i][j] === -1) {
        mine = [i, j];
        break;
      }
    }
  }
  bv.step("r", mine[0] * 16 + 8, mine[1] * 16 + 8);
  assertEqual(bv.nf, false, "标雷后 nf 变为 false");

  bv.nf = true;
  assertEqual(bv.nf, false, "BaseVideo 赋值无效，仍为 false");

  let threw = false;
  try {
    new Function("o", '"use strict"; o.nf = true;')(bv);
  } catch (e) {
    threw = e instanceof TypeError;
  }
  assertEqual(threw, true, "严格模式下赋值抛 TypeError");

  bv.free();
}

main();
