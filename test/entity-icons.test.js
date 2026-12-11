import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { build } from "vite";
import { expect, it } from "vitest";

it("TC-03-ICON-003 builds the visualizer and nested logos in an independent host", async () => {
  const cache = resolve("node_modules", ".cache");
  mkdirSync(cache, { recursive: true });
  const host = mkdtempSync(join(cache, "visualizer-host-"));
  try {
    const src = join(host, "src");
    mkdirSync(src);
    for (const name of ["hasm_visualizer", "hasm_color_pattern", "hasm_logger"]) {
      cpSync(resolve("src", name), join(src, name), {
        recursive: true,
        filter: (source) => basename(source) !== ".git",
      });
    }
    writeFileSync(join(host, "main.jsx"), [
      'import React from "react";',
      'import { createRoot } from "react-dom/client";',
      'import Visualizer from "./src/hasm_visualizer/HasmVisualizerComponent.jsx";',
      'createRoot(document.getElementById("root")).render(React.createElement(Visualizer));',
    ].join("\n"));
    const result = await build({
      configFile: false,
      root: host,
      logLevel: "silent",
      build: { write: false, minify: false, rollupOptions: { input: join(host, "main.jsx") } },
    });
    const outputs = Array.isArray(result) ? result.flatMap((item) => item.output) : result.output;
    const css = outputs.find((item) => item.type === "asset" && item.fileName.endsWith(".css"));
    expect(css).toBeDefined();
    const styles = String(css.source);
    for (const type of ["PERSON", "EXPERIENCE", "FACT", "LINK"]) {
      expect(styles).toContain(`HasmEntityIcon_${type}`);
    }
    expect(styles.match(/data:image\/svg\+xml/g)).toHaveLength(4);
  } finally {
    rmSync(host, { recursive: true, force: true });
  }
}, 30000);
