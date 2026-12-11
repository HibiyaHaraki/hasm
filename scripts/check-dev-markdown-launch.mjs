import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const packageJson = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const tauriConfig = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const beforeDevCommand = tauriConfig.build.beforeDevCommand;
const desktopDevCommand = packageJson.scripts["dev:tauri"];
const markdownBuildScript = readFileSync(new URL("./build-hasm-markdown.mjs", import.meta.url), "utf8");

function report(testId, testName, check) {
  try {
    check();
    console.log(`RESULT: PASS\nTEST ID: ${testId}\nTEST NAME: ${testName}`);
  } catch (error) {
    console.error(`RESULT: FAIL\nTEST ID: ${testId}\nTEST NAME: ${testName}\nERROR: ${error.message}`);
    process.exitCode = 1;
  }
}

report("TC-01-DEV-001", "Tauri development builds the current Markdown editor", () => {
  assert.equal(beforeDevCommand, "npm run dev:tauri");
  assert.equal(desktopDevCommand, "npm run build:markdown && npm run dev");
});

report("TC-01-DEV-002", "Markdown build failure prevents development startup", () => {
  assert.match(desktopDevCommand, /npm run build:markdown\s*&&\s*npm run dev/);
});

report("TC-01-DEV-003", "Markdown build uses Tauri's production frontend pipeline", () => {
  assert.match(markdownBuildScript, /\[tauriCli,\s*['"]build['"],\s*['"]--no-bundle['"]\]/);
  assert.match(markdownBuildScript, /cwd:\s*submoduleRoot/);
});

report("TC-01-DEV-004", "Markdown staging happens only after a successful production build", () => {
  const buildPosition = markdownBuildScript.indexOf("execFileSync(process.execPath");
  const stagePosition = markdownBuildScript.indexOf("copyFileSync(sourceExecutable, targetExecutable)");
  assert.ok(buildPosition >= 0 && stagePosition > buildPosition);
  assert.doesNotMatch(markdownBuildScript, /execFileSync\(['"]cargo['"]/);
});
