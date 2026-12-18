/// <reference types="vitest/config" />
import { build as viteBuild, defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;
const webServer = process.env.OPENIDEA_WEB_SERVER;

const VIRTUAL_MDX_GUEST = "virtual:mdx-guest-bundle";
const RESOLVED_MDX_GUEST = `\0${VIRTUAL_MDX_GUEST}`;
const VIRTUAL_ICON_SVGS = "virtual:icon-svgs";
const RESOLVED_ICON_SVGS = `\0${VIRTUAL_ICON_SVGS}`;

const ICON_MONO_LIGHT = "#6c707e";
const ICON_MONO_DARK = "#ced0d6";
const ICON_COLOR_RE = /#[0-9a-f]{3,8}\b/gi;

function svgBody(svg: string): string {
  const open = svg.indexOf("<svg");
  const start = svg.indexOf(">", open) + 1;
  const end = svg.lastIndexOf("</svg>");
  if (open < 0 || start <= 0 || end < start) return svg;
  return svg
    .slice(start, end)
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<(title|metadata)\b[\s\S]*?<\/\1>/g, "");
}

function onlyColor(body: string, color: string): boolean {
  const matches = body.match(ICON_COLOR_RE);
  return matches !== null && matches.length > 0 && matches.every((c) => c.toLowerCase() === color);
}

function minifySvg(svg: string): string {
  return svg
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<(title|metadata)\b[\s\S]*?<\/\1>/g, "")
    .replace(/\s+xmlns="http:\/\/www\.w3\.org\/2000\/svg"/g, "")
    .replace(/>\s+</g, "><")
    .replace(/\s{2,}/g, " ")
    .trim();
}

function collectSvgFiles(dir: string, prefix: string, out: Map<string, string>) {
  if (!fs.existsSync(dir)) return;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectSvgFiles(full, `${prefix}/${entry.name}`, out);
    } else if (entry.name.endsWith(".svg")) {
      out.set(`${prefix}/${entry.name}`, fs.readFileSync(full, "utf8"));
    }
  }
}

/**
 * Bundles only the SVG icons referenced by `src/ui/icons.tsx`, strips comments/metadata/whitespace,
 * and drops monochrome `_dark.svg` variants (which `icons.tsx` rewrites to `currentColor` from the
 * light variant anyway). Cuts ~375 KB from the startup-preloaded UI chunk.
 */
function iconSvgsPlugin(): Plugin {
  const uiDir = path.resolve(import.meta.dirname, "src/ui");
  const iconsFile = path.join(uiDir, "icons.tsx");
  const svgRoots = [
    [path.join(uiDir, "expui"), "./expui"],
    [path.join(uiDir, "openidea"), "./openidea"],
    [path.join(uiDir, "brands"), "./brands"],
  ] as const;
  let cachedModule: string | null = null;

  const buildModule = (): string => {
    if (cachedModule !== null) return cachedModule;
    const iconsSource = fs.readFileSync(iconsFile, "utf8");
    const referenced = new Set<string>();
    for (const match of iconsSource.matchAll(/"([a-zA-Z0-9_@./-]+)"/g)) referenced.add(match[1]!);

    const all = new Map<string, string>();
    for (const [dir, prefix] of svgRoots) collectSvgFiles(dir, prefix, all);

    const bundled: Record<string, string> = {};
    for (const [key, raw] of all) {
      const rel = key.startsWith("./expui/") ? key.slice("./expui/".length) : key.slice("./".length);
      const base = rel.replace(/(@20x20)?(_dark)?\.svg$/, "");
      if (!referenced.has(base)) continue;
      if (key.endsWith("_dark.svg") && !rel.startsWith("breakpoints/")) {
        const light = all.get(key.replace(/_dark\.svg$/, ".svg"));
        if (light && onlyColor(svgBody(light), ICON_MONO_LIGHT) && onlyColor(svgBody(raw), ICON_MONO_DARK)) {
          continue;
        }
      }
      bundled[key] = minifySvg(raw);
    }
    cachedModule = `export default ${JSON.stringify(bundled)};`;
    return cachedModule;
  };

  return {
    name: "openidea:icon-svgs",
    resolveId(id) {
      if (id === VIRTUAL_ICON_SVGS) return RESOLVED_ICON_SVGS;
      return null;
    },
    handleHotUpdate(ctx) {
      if (ctx.file === iconsFile || (ctx.file.startsWith(`${uiDir}${path.sep}`) && ctx.file.endsWith(".svg"))) {
        cachedModule = null;
        const mod = ctx.server.moduleGraph.getModuleById(RESOLVED_ICON_SVGS);
        if (mod) return [mod, ...ctx.modules];
      }
    },
    load(id) {
      if (id !== RESOLVED_ICON_SVGS) return null;
      return buildModule();
    },
  };
}

function mdxGuestBundlePlugin(): Plugin {
  let cachedBundlePromise: Promise<string> | null = null;
  const guestDir = path.resolve(import.meta.dirname, "src/features/viewers/markdown");
  const guestEntry = path.join(guestDir, "mdxGuest.tsx");

  const buildGuestIife = () => {
    if (!cachedBundlePromise) {
      cachedBundlePromise = viteBuild({
        configFile: false,
        mode: "production",
        logLevel: "silent",
        oxc: {
          jsx: {
            runtime: "automatic",
            development: false,
          },
        },
        define: {
          "process.env.NODE_ENV": JSON.stringify("production"),
        },
        build: {
          write: false,
          target: "safari15.4",
          minify: "oxc",
          sourcemap: false,
          lib: {
            entry: guestEntry,
            name: "__OpenIdeaMdxGuest",
            formats: ["iife"],
            fileName: () => "mdx-guest.js",
          },
        },
      }).then((output) => {
        const roll = Array.isArray(output) ? output[0] : output;
        if (!roll || !("output" in roll)) {
          throw new Error("Failed to bundle mdxGuest.tsx");
        }
        const chunk = roll.output.find((item) => item.type === "chunk");
        if (!chunk) throw new Error("No JS chunk produced for mdxGuest.tsx");
        return `window.__OPENIDEA_MDX_SANDBOX__ = true;\n${chunk.code}`;
      });
    }
    return cachedBundlePromise;
  };

  return {
    name: "openidea:mdx-guest-bundle",
    resolveId(id) {
      if (id === VIRTUAL_MDX_GUEST) return RESOLVED_MDX_GUEST;
      return null;
    },
    handleHotUpdate(ctx) {
      if (ctx.file.startsWith(`${guestDir}${path.sep}`) || ctx.file === guestEntry) {
        cachedBundlePromise = null;
      }
    },
    async load(id) {
      if (id !== RESOLVED_MDX_GUEST) return null;
      const code = await buildGuestIife();
      return `export default ${JSON.stringify(code)};`;
    },
  };
}

export default defineConfig(() => ({
  // Relative asset URLs keep both desktop bundles and reverse-proxied web deployments subpath-agnostic.
  base: "./",
  // WebKit needs the phone viewport before it paints the splash or measures the safe areas.
  define: {
    "import.meta.env.VITE_VIEWPORT": JSON.stringify(
      process.env.VITE_OPENIDEA_PHONE
        ? "width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover"
        : "width=device-width, initial-scale=1.0",
    ),
  },
  plugins: [react(), mdxGuestBundlePlugin(), iconSvgsPlugin()],
  resolve: {
    alias: [
      { find: "@", replacement: fileURLToPath(new URL("./src", import.meta.url)) },
      // `invoke` with remote-development routing (src/platform/tauriCore.ts).
      {
        find: /^@tauri-apps\/api\/core$/,
        replacement: fileURLToPath(new URL("./src/platform/tauriCore.ts", import.meta.url)),
      },
    ],
  },
  // Tauri: keep Rust errors visible, fixed port, don't watch the backend.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host } : undefined,
    ...(webServer
      ? {
          proxy: {
            "/api": {
              target: webServer,
              ws: true,
            },
          },
        }
      : {}),
    watch: {
      ignored: [
        "**/src-tauri/**",
        "**/crates/**",
        "**/target/**",
        // The packages' sources and builds (not `src/features/plugins`).
        `${fileURLToPath(new URL("./plugins", import.meta.url))}/**`,
      ],
    },
  },
  // The app's own entry only: plugins' web pages (`plugins/**/web-src`) are
  // separate projects with their own dependencies, never part of this bundle.
  optimizeDeps: {
    entries: ["index.html"],
    include: [
      "@tiptap/react",
      "@tiptap/starter-kit",
      "@tiptap/extension-list",
      "@tiptap/extension-table",
      "katex",
      "mermaid",
    ],
  },
  build: {
    target: "safari15.4",
    // No source maps in the shipped bundle: Tauri embeds every file in `dist/`,
    // and the maps added ~17 MB (brotli-compressed) to the app for no runtime benefit.
    sourcemap: false,
  },
  test: {
    pool: "threads",
    // Loaded CI runners occasionally push an unchanged test past the 5 s default (issue #11780).
    testTimeout: 15_000,
    environment: "jsdom",
    globals: false,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}", "perf/**/*.test.ts", "evals/**/*.test.ts", "scripts/**/*.test.ts"],
  },
}));
