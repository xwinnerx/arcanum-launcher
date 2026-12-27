// Collects the licences of the libraries in `ffmpeg-libraries.txt` into `ffmpeg-licences.txt`, each from its sources at the commit named there.
//
//     node licences/ffmpeg.mjs <an empty folder for the work>
//
// Nothing of what it brings is run. The Rust libraries inside rav1e and librsvg are collected by `cargo xtask licences`: docs/testing.md.

import { execFile, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const run = promisify(execFile);
const here = dirname(fileURLToPath(import.meta.url));
if (!process.argv[2]) throw new Error("name a folder for the work");
const work = resolve(process.argv[2]);

const FFMPEG = { name: "FFmpeg", repo: "https://github.com/FFmpeg/FFmpeg.git", commit: "aa9f7a5289e6f597d472ac07999080a699975ce7" };

const IS_LICENCE = /(^|\/)((un)?licen[cs]es?|copying|copyright|notice|patents|ftl)([-_.][^/]*)?$|(^|\/)licenses\/[^/]+$|(^|\/)[^/]*licen[cs]e[^/]*\.(txt|md)$/i;
const IS_CODE = /\.(c|h|cpp|py|pm|rs|js|in|html|png|cmake|am|sh|def)$/i;
/** Tests, documents, tools and examples: nothing of them is in a library. */
const ASIDE = /(^|\/)(tests?|lsr-tests|testing|testsuite|googletest|docs?|documentation|examples?|samples?|demos?|fuzz\w*|bench\w*|tools?|utils?|contrib|java|python|swift|android|ios|ci|\.github|debian|packaging|scripts?|build-aux|cmake|m4|perf|apps?|pages|perl|cli|premake|Xcode|visualtest)\//i;
/** The same for the heads of source files: some projects build what lies in folders like contrib and utils. */
const NO_PART = /(^|\/)(tests?|lsr-tests|testing|testsuite|test_?data|googletest|docs?|documentation|examples?|samples?|demos?|fuzz\w*|bench\w*|java|python|swift|android|ios|\.github|debian|apps?|perl|premake)\//i;
/** For whole projects, what of theirs is inside. The rest of their licences are for programs and parts that are not. */
const ONLY = {
  FFmpeg: /^LICENSE\.md$/,
  "mingw-w64": /^COPYING$|runtime\.txt$|winpthreads/,
  libiconv: /\.LIB$/,
  gnulib: /^COPYING$/,
  xz: /^COPYING(\.0BSD)?$/,
  zstd: /^LICENSE$/,
  gme: /^license\.txt$|^gme\//,
  "game-music-emu": /^license\.txt$|^gme\//,
  "Little-CMS": /^LICENSE$/,
  libxml2: /^Copyright$/,
  cairo: /^COPYING/,
  glib: /^LICENSES\/(LGPL|MIT|Apache|AFL|MPL)/,
  librsvg: /^COPYING\.LIB$/,
  rav1e: /^(LICENSE|PATENTS)$/,
  LCEVCdec: /^[^/]+$|\/(fmt|nlohmann_json|vma)\//,
  openjpeg: /^LICENSE$/,
  SDL: /^LICENSE\.txt$|hidapi\/LICENSE(-bsd|-orig)?\.txt$|yuv2rgb/,
  openmpt: /^LICENSE$|include\/(minimp3|miniz|mpg123|ogg|vorbis|zlib)\/|^src\/mpt/,
  lv2: /^COPYING$/,
  snappy: /^COPYING$/,
  kvazaar: /^LICENSE$|threadwrapper/,
  libzmq: /^LICENSE$|sha1|wepoll/,
  shaderc: /^LICENSE$/,
  glslang: /^LICENSE\.txt$/,
  "SPIRV-Headers": /^LICENSE$|MIT/,
  "SPIRV-Cross": /^LICENSE$|MIT|Khronos/,
  AMF: /^LICENSE\.txt$/,
};
/** Licences under names that say nothing of it, or in a folder that is left out otherwise. */
const ALSO = {
  freetype: ["docs/FTL.TXT", "src/bdf/README", "src/pcf/README"],
  "libssh-mirror": ["BSD"],
};
/** Parts of a project that are repositories of their own. */
const PARTS = {
  shaderc: ["third_party/glslang", "third_party/spirv-tools"],
  libjxl: ["third_party/highway"],
  libplacebo: ["3rdparty/fast_float", "3rdparty/glad"],
  mbedtls: ["tf-psa-crypto"],
  glib: ["subprojects/gvdb"],
  zimg: ["graphengine"],
};
/** Whole folders of a project that are not in the library, and of which nothing is taken from the heads of the files either. */
const NOT_BUILT = {
  "mingw-w64": /^(?!mingw-w64-(crt|headers|libraries\/winpthreads)\/)/,
  gnulib: /./,
  openmpt: /^include\/(?!minimp3|miniz|mpg123|ogg|vorbis|zlib|stb_vorbis)|^(mptrack|pluginBridge|openmpt123|libopenmpt\/(?!lib))/,
  openjpeg: /^(thirdparty|src\/bin)\//,
  "Little-CMS": /^plugins\//,
  librsvg: /^(gdk-pixbuf-loader|rsvg-bench|rsvg_convert)\//,
  chromaprint: /^src\/(cmd|3rdparty\/(?!kissfft))/,
  "pcre2": /^src\/pcre2(grep|test|demo)/,
  xz: /^src\/(xz|xzdec|lzmainfo)\//,
  // the project builds none of them into the library
  zlib: /^contrib\//,
  openssl: /^(apps|util|engines)\//,
  kvazaar: /^greatest\//,
  SDL: /^(Xcode|VisualC|WhatsNew)/,
};
/** Files for other machines and systems. */
const ELSEWHERE = /(^|[/_.-])(arm(32|64|v[78]\w*)?|aarch64|neon|sve2?|mips(64)?|msa|ppc(64)?(le)?|powerpc(64)?|altivec|vsx|riscv(64)?|rvv|loongarch(64)?|lasx|lsx|s390x?|sparc(v9)?|alpha|ia64|c64xplus|wasm\w*|emscripten|macosx?|darwin|cocoa|uikit|coreaudio|freebsd|netbsd|openbsd|solaris|haiku|os2|vms|dos|psp2?|vita|n3ds|3ds|ps2|switch|x11|wayland|kmsdrm|quartz|xcb|xlib)([/_.-]|$)/i;
const IS_SOURCE = /\.(c|cc|cpp|cxx|h|hh|hpp|hxx|inc|inl|asm|s|cl|comp|glsl)$/i;
/** What asks to be repeated wherever the program goes. */
const ASKS = /redistributions?\s+in\s+binary|binary\s+(form|redistribution)s?\s+must|copies\s+or\s+substantial\s+portions|appears?\s+in\s+all\s+copies|retain\s+the\s+above\s+copyright|include\s+the\s+above\s+copyright|above\s+copyright\s+notice/i;

const project = (repo) => repo.split("/").filter((it) => it !== "code" && it !== "code.git").pop().replace(/\.git$/, "");

function words(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("windows-1252").decode(bytes);
  }
}

const env = { ...process.env, GIT_TERMINAL_PROMPT: "0" };
async function git(at, ...args) {
  return words((await run("git", ["-C", at, ...args], { maxBuffer: 1 << 28, encoding: "buffer", env })).stdout);
}

/** The same with something to read. */
function tell(at, input, args, more = {}) {
  return new Promise((done, failed) => {
    const child = spawn("git", ["-C", at, ...args], { env: { ...env, ...more } });
    const out = [];
    let said = "";
    child.stdout.on("data", (it) => out.push(it));
    child.stderr.on("data", (it) => (said += it));
    child.on("error", failed);
    child.on("close", (code) => (code ? failed(new Error(said || `git: ${code}`)) : done(Buffer.concat(out))));
    child.stdin.on("error", () => {});
    child.stdin.end(input);
  });
}

/** Many files at once: git would bring them one by one. */
async function readAll(place, hashes) {
  const ask = `${hashes.join("\n")}\n`;
  const known = (await tell(place, ask, ["cat-file", "--batch-check"], { GIT_NO_LAZY_FETCH: "1" })).toString();
  const missing = known.split("\n").filter((it) => it.endsWith(" missing")).map((it) => it.split(" ")[0]);
  if (missing.length) {
    const how = ["-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "--no-tags", "--no-write-fetch-head", "--filter=blob:none", "--stdin", "origin"];
    await tell(place, `${missing.join("\n")}\n`, how);
  }
  const all = await tell(place, ask, ["cat-file", "--batch"]);
  const texts = [];
  for (let at = 0; at < all.length; ) {
    const end = all.indexOf(10, at);
    const size = Number(all.toString("latin1", at, end).split(" ")[2]);
    texts.push(words(all.subarray(end + 1, end + 1 + size)));
    at = end + size + 2;
  }
  return texts;
}

/** The tree of a commit without its files: they are brought one by one when they are read. */
function bring(repo, commit) {
  const place = join(work, "git", `${basename(repo, ".git")}-${commit.slice(0, 8)}`);
  // two libraries may take the same sources
  if (!brought.has(place)) brought.set(place, take(place, repo, commit));
  return brought.get(place);
}
const brought = new Map();

async function take(place, repo, commit) {
  const at = "refs/at";
  if (existsSync(place) && (await git(place, "rev-parse", "-q", "--verify", at).catch(() => ""))) return { place, at };
  mkdirSync(place, { recursive: true });
  await git(place, "init", "-q", "--bare");
  await git(place, "config", "remote.origin.url", repo);
  await git(place, "config", "remote.origin.promisor", "true");
  await git(place, "config", "remote.origin.partialclonefilter", "blob:none");
  try {
    await git(place, "fetch", "-q", "--filter=blob:none", "--depth", "1", "origin", commit);
    await git(place, "update-ref", at, (await git(place, "rev-parse", "FETCH_HEAD^{commit}")).trim());
  } catch {
    // not every server gives out a commit by its number
    await git(place, "fetch", "-q", "--filter=blob:none", "origin", "+refs/heads/*:refs/remotes/origin/*", "+refs/tags/*:refs/tags/*");
    await git(place, "update-ref", at, (await git(place, "rev-parse", `${commit}^{commit}`)).trim());
  }
  return { place, at };
}

/** The comments of a file that ask to be repeated, without their frames. */
function heads(text, asks = ASKS) {
  if (!asks.test(text)) return [];
  const comments = text.replaceAll("\r", "").match(/\/\*[\s\S]*?\*\/|(^[ \t]*(\/\/|;|#|dnl|%).*\n)+/gm) ?? [];
  return comments.filter((it) => asks.test(it)).map((it) => it
    .replace(/^\s*\/\*[*!=\- ]*|[*=\- ]*\*\/\s*$/g, "")
    .replace(/^[ \t]*(\*+|\/\/+!?|;+|#+|%+)(?=\s|$)[ \t]?/gm, "")
    .replace(/^[ \t]*[-=*#/;]{8,}[ \t]*$/gm, "")
    .replace(/[ \t]*[*|][ \t]*$/gm, "")
    .replace(/\n{3,}/g, "\n\n"));
}

async function licences({ name, repo, commit }) {
  if (repo.includes("svn.")) {
    const texts = ["COPYING", "LICENSE"].map(async (path) => {
      const answer = await fetch(`${repo}/${path}?p=${commit.slice(1)}`);
      if (!answer.ok) throw new Error(`${name}: ${path}: ${answer.status}`);
      return { path, text: await answer.text() };
    });
    return [{ name, files: await Promise.all(texts) }];
  }
  const { place, at } = await bring(repo, commit);
  const read = (path) => git(place, "show", `${at}:${path}`);
  const tree = (await git(place, "ls-tree", "-r", at)).trim().split("\n").map((line) => {
    const [, mode, kind, hash, path] = line.match(/^(\d+) (\w+) (\w+)\t(.*)$/);
    return { mode, kind, hash, path };
  });
  const only = ONLY[project(repo)] ?? /./;
  const also = ALSO[project(repo)] ?? [];
  const aside = NOT_BUILT[project(repo)] ?? /^$/;
  const files = [];
  for (const { mode, path } of tree) {
    // 12…: a link to another file
    const is = IS_LICENCE.test(path) && !IS_CODE.test(path) && !ASIDE.test(path) && only.test(path);
    if (mode.startsWith("10") && (is || also.includes(path))) files.push({ path, text: await read(path) });
  }
  for (const path of also) {
    if (!files.some((it) => it.path === path)) throw new Error(`${name}: ${path} is not there`);
  }
  const sources = tree.filter(({ mode, path }) => mode.startsWith("10") && IS_SOURCE.test(path) && !NO_PART.test(path) && !ELSEWHERE.test(path) && !aside.test(path));
  if (sources.length) {
    const texts = await readAll(place, sources.map((it) => it.hash));
    // the only place where this one names its author
    const asks = project(repo) === "proxy-libintl" ? /copyright/i : ASKS;
    sources.forEach(({ path }, n) => heads(texts[n], asks).forEach((text) => files.push({ path, text, isHead: true })));
  }
  if (!files.length) throw new Error(`${name}: no licence in ${repo}`);
  const all = [{ name, files }];
  for (const path of PARTS[project(repo)] ?? []) {
    const link = tree.find((it) => it.path === path && it.kind === "commit");
    let from;
    let hash;
    if (link) {
      const told = (await read(".gitmodules")).split("[submodule").find((it) => new RegExp(`path = ${path}\\s`).test(it));
      from = new URL(told.match(/url = (\S+)/)[1], `${repo}/`).href;
      hash = link.hash;
    } else {
      // shaderc keeps a list of its own
      const told = (await read("DEPS")).match(new RegExp(`'${path}':\\s*Var\\('(\\w+)'\\) \\+ '([^@]+)@' \\+\\s*Var\\('(\\w+)'\\)`));
      const value = async (key) => (await read("DEPS")).match(new RegExp(`'${key}':\\s*'([^']+)'`))[1];
      from = (await value(told[1])) + told[2];
      hash = await value(told[3]);
    }
    all.push(...(await licences({ name: `${name}: ${basename(path)}`, repo: from, commit: hash })));
  }
  return all;
}

const list = readFileSync(join(here, "ffmpeg-libraries.txt"), "utf8");
const libraries = [FFMPEG, ...[...list.matchAll(/^(\S+) +(https:\S+)\n +(\S+)$/gm)].map(([, name, repo, commit]) => ({ name, repo, commit }))];
const found = new Array(libraries.length);
const wrong = [];
let next = 0;
await Promise.all(Array.from({ length: 10 }, async () => {
  while (next < libraries.length) {
    const n = next++;
    found[n] = await licences(libraries[n]).catch((e) => (wrong.push(`${libraries[n].name}: ${e.stderr || e.message}`), []));
  }
}));
if (wrong.length) throw new Error(wrong.join("\n"));

// each text once, under the names of all that have it; the same words are often framed and broken into lines differently
const texts = new Map();
const plain = (text) => text.toLowerCase().split(/[^\p{L}\p{N}@]+/u).filter(Boolean).join(" ");
const put = (name, path, text) => {
  const same = plain(text);
  if (!texts.has(same)) texts.set(same, { text: text.replaceAll("\r", "").replace(/[ \t]+$/gm, "").replace(/^\n+|\n+$/g, ""), of: new Map() });
  const { of } = texts.get(same);
  of.set(name, [...(of.get(name) ?? []), path]);
};
for (const { name, files } of found.flat()) files.filter((it) => !it.isHead).forEach(({ path, text }) => put(name, path, text));
for (const { name, files } of found.flat()) {
  // what the library's own licence says already is not repeated
  const said = files.filter((it) => !it.isHead).map((it) => plain(it.text));
  for (const { path, text } of files.filter((it) => it.isHead)) {
    if (!said.some((it) => it.includes(plain(text)))) put(name, path, text);
  }
}
const line = "=".repeat(80);
const whose = ([name, paths]) => `${name} (${paths.slice(0, 3).join(", ")}${paths.length > 3 ? ` and ${paths.length - 3} more` : ""})`;
const letter = [...texts.values()].map(({ text, of }) => `\n${line}\n${[...of].map(whose).join("\n")}\n${line}\n\n${text}\n`);
writeFileSync(join(here, "ffmpeg-licences.txt"), `The licences of FFmpeg and of the libraries it was built with, as they lie with the sources named in LIBRARIES.txt. The Rust libraries inside
rav1e and librsvg are in LICENCES-rav1e.txt and LICENCES-librsvg.txt. Where the authors of a part wrote their licence only at the head of its files, it
is taken from there.

This software is based in part on the work of the Independent JPEG Group.
Portions of this software are based in part on the work of the FreeType Team (https://freetype.org).
${letter.join("")}`);
for (const { name, files } of found.flat()) {
  const heads = files.filter((it) => it.isHead).length;
  console.log(`${name}: ${files.filter((it) => !it.isHead).map((it) => it.path).join(", ")}${heads ? ` + ${heads} heads` : ""}`);
}
console.log(`${libraries.length} sources, ${texts.size} different texts`);
