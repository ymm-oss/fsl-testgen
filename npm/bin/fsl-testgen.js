#!/usr/bin/env node
"use strict";
// Runs the executable of this platform, which the release puts next to this file.
const { spawnSync } = require("node:child_process");
const { existsSync } = require("node:fs");
const { constants } = require("node:os");
const { join } = require("node:path");

const PLATFORMS = { linux: "linux", darwin: "macos", win32: "windows" };
const name = `fsl-testgen-${PLATFORMS[process.platform] ?? process.platform}-${process.arch}`;
const file = join(__dirname, process.platform === "win32" ? `${name}.exe` : name);

if (!existsSync(file)) {
  console.error(
    `fsl-testgen: no executable for ${process.platform} ${process.arch}; ` +
      "build it from source: https://github.com/ymm-oss/fsl-testgen#building",
  );
  process.exit(1);
}
const run = spawnSync(file, process.argv.slice(2), { stdio: "inherit" });
if (run.error) {
  console.error(`fsl-testgen: ${file}: ${run.error.message}`);
  process.exit(1);
}
process.exit(run.signal ? 128 + constants.signals[run.signal] : run.status);
