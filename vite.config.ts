/// <reference types="vitest/config" />
import { build as viteBuild, defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import process from "node:process";
import { asciiSourcePlugin } from "./scripts/ascii-source.ts";
import { linkedSourceMapsPlugin } from "./scripts/linked-source-maps.ts";

const host = process.env.TAURI_DEV_HOST;
const webServer = process.env.OPENIDEA_WEB_SERVER;

const VIRTUAL_MDX_GUEST = "virtual:mdx-guest-bundle";
const RESOLVED_MDX_GUEST = `\0${VIRTUAL_MDX_GUEST}`;
const VIRTUAL_ICONS_CORE = "virtual:icons-core";
const VIRTUAL_ICONS_REST = "virtual:icons-rest";
const RESOLVED_ICONS_CORE = `\0${VIRTUAL_ICONS_CORE}`;
const RESOLVED_ICONS_REST = `\0${VIRTUAL_ICONS_REST}`;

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
 * Splits referenced icon SVG strings into a small core set used by the first frame and the rest,
 * loaded after start-up. Also strips comments/metadata/whitespace and drops monochrome `_dark.svg`
 * variants (which `icons.tsx` rewrites to `currentColor` from the light variant anyway).
 */
function iconsPlugin(eager: boolean): Plugin {
  const uiDir = path.resolve(import.meta.dirname, "src/ui");
  const iconsFile = path.join(uiDir, "icons.tsx");
  const svgRoots = [
    [path.join(uiDir, "expui"), "./expui"],
    [path.join(uiDir, "openidea"), "./openidea"],
    [path.join(uiDir, "brands"), "./brands"],
  ] as const;
  const core = [
    "expui/nodes/",
    "expui/toolwindows/",
    "expui/general/",
    "openidea/nodes/",
    "openidea/toolwindows/",
    "openidea/general/",
    "openidea/projects/",
  ];
  const coreFiles = new Set(["expui/fileTypes/text.svg", "expui/fileTypes/unknown.svg"]);
  let cached: { core: string; restIndex: string; restFolders: Map<string, string> } | null = null;

  const buildModules = () => {
    if (cached) return cached;
    const iconsSource = fs.readFileSync(iconsFile, "utf8");
    const referenced = new Set<string>();
    for (const match of iconsSource.matchAll(/"([a-zA-Z0-9_@./-]+)"/g)) referenced.add(match[1]!);

    const all = new Map<string, string>();
    for (const [dir, prefix] of svgRoots) collectSvgFiles(dir, prefix, all);

    const coreIcons: Record<string, string> = {};
    const restByFolder = new Map<string, Record<string, string>>();
    for (const [key, raw] of all) {
      const relWithPrefix = key.slice("./".length);
      const rel = key.startsWith("./expui/") ? key.slice("./expui/".length) : relWithPrefix;
      const base = rel.replace(/(@20x20)?(_dark)?\.svg$/, "");
      if (!referenced.has(base)) continue;
      if (key.endsWith("_dark.svg") && !rel.startsWith("breakpoints/")) {
        const light = all.get(key.replace(/_dark\.svg$/, ".svg"));
        if (light && onlyColor(svgBody(light), ICON_MONO_LIGHT) && onlyColor(svgBody(raw), ICON_MONO_DARK)) {
          continue;
        }
      }
      const inCore = eager || core.some((prefix) => relWithPrefix.startsWith(prefix)) || coreFiles.has(relWithPrefix);
      const minified = minifySvg(raw);
      if (inCore) {
        coreIcons[key] = minified;
      } else {
        const folder = relWithPrefix.slice(0, relWithPrefix.lastIndexOf("/"));
        let bucket = restByFolder.get(folder);
        if (!bucket) {
          bucket = {};
          restByFolder.set(folder, bucket);
        }
        bucket[key] = minified;
      }
    }
    const folders = [...restByFolder.keys()].sort();
    const restEntries = folders.map(
      (folder) => `${JSON.stringify(folder)}: () => import(${JSON.stringify(`${VIRTUAL_ICONS_REST}/${folder}`)})`,
    );
    const restFolders = new Map<string, string>();
    for (const [folder, icons] of restByFolder) {
      restFolders.set(folder, `export default ${JSON.stringify(icons)};`);
    }
    cached = {
      core: `export default ${JSON.stringify(coreIcons)};`,
      restIndex: `export default { ${restEntries.join(", ")} };`,
      restFolders,
    };
    return cached;
  };

  return {
    name: "openidea:icons",
    resolveId(id) {
      if (id === VIRTUAL_ICONS_CORE) return RESOLVED_ICONS_CORE;
      if (id === VIRTUAL_ICONS_REST || id.startsWith(`${VIRTUAL_ICONS_REST}/`)) return `\0${id}`;
      return null;
    },
    handleHotUpdate(ctx) {
      if (ctx.file === iconsFile || (ctx.file.startsWith(`${uiDir}${path.sep}`) && ctx.file.endsWith(".svg"))) {
        const prev = cached;
        cached = null;
        const ids = [
          RESOLVED_ICONS_CORE,
          RESOLVED_ICONS_REST,
          ...(prev ? [...prev.restFolders.keys()].map((f) => `${RESOLVED_ICONS_REST}/${f}`) : []),
        ];
        const invalidated = ids
          .map((id) => ctx.server.moduleGraph.getModuleById(id))
          .filter((mod) => mod !== undefined);
        if (invalidated.length > 0) return [...invalidated, ...ctx.modules];
      }
    },
    load(id) {
      if (id === RESOLVED_ICONS_CORE) return buildModules().core;
      if (id === RESOLVED_ICONS_REST) return buildModules().restIndex;
      if (id.startsWith(`${RESOLVED_ICONS_REST}/`)) {
        const folder = id.slice(RESOLVED_ICONS_REST.length + 1);
        return buildModules().restFolders.get(folder) ?? "export default {};";
      }
      return null;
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

export default defineConfig(({ mode }) => ({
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
  plugins: [
    iconsPlugin(mode !== "production" && mode !== "perf"),
    react(),
    mdxGuestBundlePlugin(),
    asciiSourcePlugin(),
    linkedSourceMapsPlugin(),
  ],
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
    // Preloading adds a `<link>` for every chunk a dynamic import needs, about 800 while the
    // features start. The files are local, so it saves nothing. Styles still load with their chunk.
    modulePreload: false,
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
