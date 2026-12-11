import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import net from "node:net";
import { tmpdir } from "node:os";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const requireEditor = createRequire(path.join(root, "src-tauri", "hasm_markdown", "package.json"));
const { chromium } = requireEditor("playwright");
const executable = path.join(root, "src-tauri", "binaries", "hasm_markdown.exe");
const testId = "TC-05-NATIVE-001";
const testName = "Staged editor opens target Markdown in its own native frontend";
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let temp;
let child;
let browser;

async function availablePort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  return port;
}

async function run() {
  assert.equal(process.platform, "win32", "Native WebView smoke test requires Windows");
  temp = await mkdtemp(path.join(tmpdir(), "hasm-markdown-native-"));
  const target = path.join(temp, "entity");
  await mkdir(path.join(target, "assets"), { recursive: true });
  await writeFile(path.join(target, "main.md"), "# Native editor smoke\n");
  const port = await availablePort();
  child = spawn(executable, [target], {
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: path.join(temp, "webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
    stdio: "ignore",
  });
  let spawnError;
  child.once("error", (error) => { spawnError = error; });
  for (let attempt = 0; attempt < 80; attempt++) {
    if (spawnError) throw spawnError;
    if (child.exitCode !== null) throw new Error(`Editor exited with code ${child.exitCode}`);
    try {
      browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 500 });
      break;
    } catch {
      await delay(250);
    }
  }
  assert.ok(browser, "WebView2 remote debugging did not become available");
  let page;
  for (let attempt = 0; attempt < 80; attempt++) {
    page = browser.contexts().flatMap((context) => context.pages()).find((candidate) => candidate.url().startsWith("http://tauri.localhost/"));
    if (page) break;
    await delay(250);
  }
  assert.ok(page, "Production editor WebView not found");
  await page.getByText("Native editor smoke", { exact: false }).first().waitFor({ timeout: 30000 });
  assert.ok(await page.locator('[contenteditable="true"]').count(), "Markdown editor did not open");
  assert.equal(await page.getByText("Application validation failed").count(), 0, "Host validation page appeared in the editor");
}

let failure;
try {
  await run();
} catch (error) {
  failure = error;
} finally {
  if (browser) {
    try {
      await browser.close();
    } catch (error) {
      failure ??= error;
    }
  }
  if (child && child.exitCode === null && child.pid) {
    const exited = new Promise((resolve) => child.once("exit", resolve));
    child.kill();
    await Promise.race([exited, delay(3000)]);
  }
  if (temp) {
    try {
      await rm(temp, { recursive: true, force: true, maxRetries: 30, retryDelay: 500 });
    } catch (error) {
      failure ??= new Error(`Could not remove test directory ${temp}: ${error.message}`);
    }
  }
}
if (failure) {
  console.error(`RESULT: FAIL\nTEST ID: ${testId}\nTEST NAME: ${testName}\nERROR: ${failure.stack || failure}`);
  process.exitCode = 1;
} else {
  console.log(`RESULT: PASS\nTEST ID: ${testId}\nTEST NAME: ${testName}`);
}
