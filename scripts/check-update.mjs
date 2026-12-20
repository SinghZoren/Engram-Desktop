// Exercise the actual portable update helper and restart with disposable binaries.
// The signed macOS bundle has a different layout and needs a Mac to validate.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";

if (process.platform === "darwin") process.exit(0);
const ext = process.platform === "win32" ? ".exe" : "";
const binaries = ["engram-desktop","engram","engram-gateway","engram-mcp","engram-daemon"].map(name => name+ext);
const root = mkdtempSync(join(tmpdir(), "engram-upgrade-test-"));
try {
  const stage = join(root,".engram-update-test");
  const next = join(stage,"next");
  mkdirSync(next,{recursive:true});
  const helper = join(stage,"engram-updater"+ext);
  copyFileSync(resolve(process.env.ENGRAM_BIN_DIR || "target/debug",binaries[0]),helper);
  // A stand-in for the new desktop. No real app, gateway or coding tool opens.
  writeFileSync(join(root,"restart.rs"),'fn main(){std::fs::write("restarted",b"ok").unwrap();}');
  execFileSync("rustc",["restart.rs","-o",join(next,binaries[0])],{cwd:root});
  writeFileSync(join(root,"user-data"),"intact");
  const digest = createHash("sha256");
  for(const name of binaries){
    writeFileSync(join(root,name),"original");
    if(name!==binaries[0]) writeFileSync(join(next,name),"replacement");
    digest.update(createHash("sha256").update(readFileSync(join(next,name))).digest());
  }
  execFileSync(helper,["--apply-update",digest.digest("hex")],{
    input:Buffer.of(1), cwd:stage,env:{...process.env,ENGRAM_HOME:root},timeout:20000,windowsHide:true,
  });
  for(let i=0;i<50&&!existsSync(join(root,"restarted"));i++) await delay(100);
  assert.equal(readFileSync(join(root,"restarted"),"utf8"),"ok");
  assert.equal(readFileSync(join(root,"user-data"),"utf8"),"intact");
  for (const name of binaries) {
    assert.deepEqual(readFileSync(join(stage,"previous",name),"utf8"),"original");
    if (name!==binaries[0]) assert.equal(readFileSync(join(root,name),"utf8"),"replacement");
  }
  console.log("Updater switched all five programs, preserved unrelated data and restarted the test desktop.");
} finally {
  rmSync(root,{recursive:true,force:true,maxRetries:5});
}
