// Run with a desktop built using --features engram-desktop/visual-tests.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { once } from "node:events";
import { setTimeout as wait } from "node:timers/promises";

const bin = resolve(process.env.ENGRAM_BIN_DIR || "target/debug");
for (const [restore, background] of [[false,true],[true,true],[false,false],[true,false]]) {
  const dir = mkdtempSync(join(tmpdir(), "engram-tray-"));
  const env = { ...process.env, ENGRAM_HOME: dir };
  for (const key of Object.keys(env)) {
    if (key.startsWith("ENGRAM_") && key !== "ENGRAM_HOME") delete env[key];
  }
  const run = (name, ...args) => spawnSync(
    join(bin, name + (process.platform === "win32" ? ".exe" : "")), args,
    { env, timeout: 30000, windowsHide: true, encoding: "utf8" },
  );
  try {
    const listener = createServer();
    listener.listen(0, "127.0.0.1");
    await once(listener, "listening");
    const port = listener.address().port;
    listener.close();
    await once(listener, "close");
    const config = JSON.stringify({ port, public_url: "https://tray.example.org" });
    const path = join(dir, "gateway-settings.json");
    writeFileSync(path, config);
    if (restore) writeFileSync(join(dir, "desktop-login-gateway"), "");
    const desktop = run("engram-desktop", ...(background ? ["--background"] : []), "--tray-test");
    assert.equal(desktop.status, 0, desktop.error?.message || desktop.stderr);
    assert.match(desktop.stdout, /Tray lifecycle verified/);
    assert.equal(readFileSync(path, "utf8"), config);
    for (let i = 0; i < 50 && run("engram", "status").status === 0; i++) await wait(100);
    assert.notEqual(run("engram", "status").status, 0);
    console.log(background ? "Sign-in" : "Normal launch", restore ? "Saved gateway resumed" : "Gateway remained off", "·", desktop.stdout.trim());
  } finally {
    run("engram", "daemon", "stop");
    await wait(200);
    rmSync(dir, { recursive: true, force: true, maxRetries: 4 });
  }
}
