// Launch exactly what the user extracts. Exercise the no-Metal path on a
// graphical macOS runner, including the Intel build under Rosetta on arm64.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { once } from "node:events";

assert.equal(process.platform, "darwin");
const dir = mkdtempSync(join(tmpdir(), "engram-mac-"));
const arch = process.argv.includes("--intel") ? "x64" : "arm64";
const env = { ...process.env };
for (const key of Object.keys(env)) if (key.startsWith("ENGRAM_")) delete env[key];
env.ENGRAM_HOME = dir;
env.ENGRAM_SOFTWARE_RENDERER = "1";
let bin = resolve("target/debug");
let proc;
try {
  if (process.argv.includes("--bundle")) {
    execFileSync("tar", ["-xzf", "dist/Engram-macOS-" + arch + ".tar.gz", "-C", dir]);
    const app = join(dir, "Engram", "Engram.app");
    const contents = join(app, "Contents");
    bin = join(contents, "MacOS");
    execFileSync("codesign", ["--verify", "--deep", "--strict", app]);
    const icon = execFileSync("plutil", ["-extract", "CFBundleIconFile", "raw", join(contents, "Info.plist")], {encoding:"utf8"}).trim();
    assert.equal(icon, "Engram.icns");
    assert.ok(statSync(join(contents, "Resources", icon)).size > 512);
    execFileSync("lipo", [join(bin,"engram-desktop"), "-verify_arch", arch === "x64" ? "x86_64" : "arm64"]);
  }
  const run = (...args) => execFileSync(join(bin, "engram"), args, { env, stdio:"pipe", timeout:5000 });
  proc = spawn(join(bin,"engram-desktop"), [], { env, stdio:["ignore","ignore","pipe"] });
  let output = "";
  proc.stderr.on("data", data => { output += data; });
  let started = false;
  for (let i=0; i<150; i++) {
    await sleep(200);
    if (proc.exitCode !== null || proc.signalCode) break;
    if (output.includes("presented Core Graphics window") && existsSync(join(dir, "core.lock"))) {
      try { run("status"); started = true; break; } catch { /* Core is starting. */ }
    }
  }
  assert.ok(started, "No desktop frame and Core handshake. " + output.slice(-3000));
  await sleep(900);
  assert.ok(proc.exitCode === null && !proc.signalCode, output.slice(-3000));
  console.log(arch + " · Core Graphics frame presented and Core responded");
} finally {
  if (proc && proc.exitCode === null && !proc.signalCode) {
    const closed = once(proc, "exit");
    proc.kill();
    await closed;
  }
  if (existsSync(join(dir,"core.lock"))) {
    execFileSync(join(bin, "engram"), ["daemon","stop"], { env, timeout:5000 });
    await sleep(400);
  }
  rmSync(dir, {recursive:true, force:true});
}
