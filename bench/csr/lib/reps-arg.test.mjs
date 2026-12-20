import { test } from "node:test";
import assert from "node:assert/strict";
import { extractRepsArg, DEFAULT_REPS } from "./reps-arg.mjs";

test("未指定は既定 25 で argv をそのまま残す", () => {
  assert.deepEqual(extractRepsArg(["--framework", "vanilla"]), {
    reps: DEFAULT_REPS,
    clearReps: DEFAULT_REPS,
    rest: ["--framework", "vanilla"],
  });
  assert.equal(DEFAULT_REPS, 25);
});

test("境界値 1 と 1000 は受理する", () => {
  assert.equal(extractRepsArg(["--reps", "1"]).reps, 1);
  assert.equal(extractRepsArg(["--reps", "1000"]).reps, 1000);
});

test("0・1001・負数・小数・非数値は拒否する", () => {
  for (const v of ["0", "1001", "-5", "2.5", "abc", "1e2", ""]) {
    assert.ok(extractRepsArg(["--reps", v]).error, v);
  }
});

test("値の欠落と重複は拒否する", () => {
  assert.ok(extractRepsArg(["--reps"]).error);
  assert.ok(extractRepsArg(["--reps", "5", "--reps", "5"]).error);
});

test("--framework と併用すると --reps だけが取り除かれる", () => {
  assert.deepEqual(extractRepsArg(["--framework", "fandhe", "--reps", "100"]), {
    reps: 100,
    clearReps: 100,
    rest: ["--framework", "fandhe"],
  });
});

test("--framework の値位置にある --reps は抜き取らず rest へ残す", () => {
  assert.deepEqual(extractRepsArg(["--framework", "--reps", "10", "vanilla"]), {
    reps: DEFAULT_REPS,
    clearReps: DEFAULT_REPS,
    rest: ["--framework", "--reps", "10", "vanilla"],
  });
  assert.deepEqual(extractRepsArg(["--framework"]), { reps: DEFAULT_REPS, clearReps: DEFAULT_REPS, rest: ["--framework"] });
});

test("--clear-reps は clear だけの反復数で、未指定なら --reps と同じ", () => {
  assert.deepEqual(extractRepsArg(["--framework", "lit", "--clear-reps", "5", "--reps", "100"]), {
    reps: 100,
    clearReps: 5,
    rest: ["--framework", "lit"],
  });
  assert.deepEqual(extractRepsArg(["--clear-reps", "5"]), { reps: DEFAULT_REPS, clearReps: 5, rest: [] });
});

test("--clear-reps の範囲外・欠落・重複は拒否する", () => {
  for (const v of ["0", "1001", "-5", "2.5", "abc", "1e2", ""]) {
    assert.match(extractRepsArg(["--clear-reps", v]).error, /--clear-reps/, v);
  }
  assert.ok(extractRepsArg(["--clear-reps"]).error);
  assert.ok(extractRepsArg(["--clear-reps", "5", "--clear-reps", "5"]).error);
});
