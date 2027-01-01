// What color each word gets, by the same library that VS Code uses.

import assert from "node:assert";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { test } from "node:test";

const require = createRequire(import.meta.url);
const oniguruma = require("vscode-oniguruma");
const { INITIAL, parseRawGrammar, Registry } = require("vscode-textmate");

const HERE = new URL("..", import.meta.url);
const FILE = new URL("syntaxes/carnelian.tmLanguage.json", HERE);
const ROOT = new URL("../..", HERE);

await oniguruma.loadWASM(readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm")));
const registry = new Registry({
  onigLib: Promise.resolve({
    createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
    createOnigString: (text) => new oniguruma.OnigString(text),
  }),
  loadGrammar: async (scope) => {
    if (scope === "source.rust") {
      return { scopeName: scope, patterns: [{ match: "\\w+", name: "word.rust" }], repository: {} };
    }
    return parseRawGrammar(readFileSync(FILE, "utf-8"), "carnelian.json");
  },
});
const grammar = await registry.loadGrammar("source.carnelian");

/** Every piece of a program with the innermost name for it, line by line. */
function pieces(program) {
  let state = INITIAL;
  return program.split("\n").map((line) => {
    const read = grammar.tokenizeLine(line, state);
    state = read.ruleStack;
    return read.tokens.map((one) => ({
      text: line.slice(one.startIndex, one.endIndex),
      scopes: one.scopes,
      scope: one.scopes.at(-1).replace(/\.carnelian$/, ""),
    }));
  });
}

/** The name for the first piece with this text. */
function scope(program, text) {
  const found = pieces(program).flat().find((one) => one.text.trim() === text);
  assert.ok(found, `nothing is \`${text}\` in ${program}`);
  return found.scope;
}

test("waiting for an async call keeps the function and error visible", () => {
  const line = "async def fetch():\n    return await read() or raise";
  assert.equal(scope(line, "async"), "keyword.control");
  assert.equal(scope(line, "fetch"), "entity.name.function");
  assert.equal(scope(line, "await"), "keyword.control");
  assert.equal(scope(line, "or raise"), "keyword.control.exception");
});

test("what may fail stands out", () => {
  const line = "    port = load(path) or raise ConfigError(name)";
  assert.equal(scope("port = load(path) or stop", "or stop"), "keyword.control.exception");
  assert.equal(scope(line, "or raise"), "keyword.control.exception");
  assert.equal(scope("found = a or b", "or"), "keyword.operator.logical");
  assert.equal(scope("def f() -> int raise IoError, Bad:", "raise"), "keyword.control.exception");
  const callback = "type Reader = () -> str raise IoError";
  assert.equal(scope(callback, "raise"), "keyword.control.exception");
  assert.equal(scope(callback, "IoError"), "entity.name.type");
});

test("fallback after a call is a handler, elsewhere it can be a name", () => {
  assert.equal(scope("port = int(text) fallback 5", "fallback"), "keyword.control.exception");
  assert.equal(scope("remove_file(path) fallback pass", "fallback"), "keyword.control.exception");
  assert.equal(scope("int(t) + 1 fallback -1", "fallback"), "keyword.control.exception");
  assert.equal(scope("int(t) if ok else a fallback 0", "fallback"), "keyword.control.exception");
  assert.equal(scope("return fallback(x)", "fallback"), "entity.name.function.call");
  assert.notEqual(scope("x or fallback", "fallback"), "keyword.control.exception");
  assert.equal(scope("def fallback():", "fallback"), "entity.name.function");
  assert.notEqual(scope("return fallback", "fallback"), "keyword.control.exception");
});

test("declarations have their names", () => {
  assert.equal(scope("def top[T: Ordered](items: list[T]) -> T:", "top"), "entity.name.function");
  assert.equal(scope("enum Event:", "Event"), "entity.name.type.class");
  assert.equal(scope("implement Discount for Percent:", "for"), "storage.type.implement");
  assert.equal(scope("def grow(mutable rows: list[int]):", "mutable"), "storage.modifier");
  assert.equal(scope("def grow(mutable rows: list[int]):", "int"), "support.type");
});

test("the lines at the top are read as sentences", () => {
  const program = "from rust.regex import Regex\n\nexport Event, read_log to python(release_gil=True)";
  assert.equal(scope(program, "rust.regex"), "entity.name.namespace");
  assert.equal(scope(program, "export"), "keyword.control.export");
  assert.equal(scope(program, "to"), "keyword.control.export");
  assert.equal(scope(program, "python"), "support.other.python");
  assert.equal(scope("export = 3", "export"), "variable.other");
});

test("a value in a text is a value", () => {
  const line = 'print(f"{name!r} {{x}} {total(a):.2f}", r"\\d\\"", b"\\x00")';
  assert.equal(scope(line, "!r"), "constant.other.conversion");
  assert.equal(scope('f"{ amount = !r:>8}"', "="), "keyword.operator.debug");
  assert.equal(scope(line, "total"), "entity.name.function.call");
  assert.equal(scope(line, ":.2f"), "constant.other.format");
  assert.equal(scope(line, "{{"), "constant.character.escape");
  assert.equal(scope(line, "\\x00"), "constant.character.escape");
  assert.equal(pieces(line)[0].at(-1).text, ")");
  assert.equal(pieces(line)[0].at(-1).scopes.length, 1);
});

test("literal prefixes and numbers", () => {
  assert.equal(scope('Rf"\\{count()!s}"', "count"), "entity.name.function.call");
  assert.equal(scope('f"{n!s}"', "!s"), "constant.other.conversion");
  assert.equal(scope('F"\\N{SNOWMAN}"', "\\N{SNOWMAN}"), "constant.character.escape");
  assert.equal(scope("~5", "~"), "keyword.operator.arithmetic");
  for (const number of [".5", "5.", "5.e1_0"]) {
    assert.equal(scope(`x = ${number}`, number), "constant.numeric.float");
  }
});

test("one item from an iterator", () => {
  assert.equal(scope("def songs() -> yield str:", "yield"), "keyword.control");
  assert.equal(scope("yield title", "yield"), "keyword.control");
  assert.equal(scope("queue: Iterator[str]", "Iterator"), "support.type");
  assert.equal(scope("next(queue)", "next"), "support.function.builtin");
});

test("a template keeps its values separate", () => {
  assert.equal(scope('page: Template[int] = t"{count()}"', "Template"), "support.type");
  assert.equal(scope('t"""one\n{count()}\ntwo"""', "count"), "entity.name.function.call");
});

test("a function decorator has a name", () => {
  assert.equal(scope("@trace", "trace"), "entity.name.function.decorator");
});

test("each alternative in a union keeps its type color", () => {
  const definition = "type Id = int | str";
  assert.equal(scope(definition, "int"), "support.type");
  assert.equal(scope(definition, "str"), "support.type");
});

test("a name in a condition gets a value", () => {
  assert.equal(scope("if (n := len(xs)) > 3:", ":="), "keyword.operator.assignment");
});

test("the stars in parameters and calls are operators", () => {
  assert.equal(scope("def f(*xs: int, **opts: str):", "*"), "keyword.operator.arithmetic");
  assert.equal(scope("f(*xs, **opts)", "**"), "keyword.operator.arithmetic");
});

test("stars in collection literals are operators", () => {
  assert.equal(scope("head, *tail = xs", "*"), "keyword.operator.arithmetic");
  assert.equal(scope("[0, *xs]", "*"), "keyword.operator.arithmetic");
  assert.equal(scope('{**a, "x": 1}', "**"), "keyword.operator.arithmetic");
});

test("every loop in a comprehension is a keyword", () => {
  const [line] = pieces("[x for row in rows if row for x in row]");
  const heads = line.filter((part) => part.text === "for");
  assert.equal(heads.length, 2);
  assert.ok(heads.every((part) => part.scope.startsWith("keyword.control")));
});

test("Rust is Rust up to the line that is no deeper", () => {
  const program = "def now() -> int:\n    rust:\n        let a = 1;\n\n        a\n\n\ndef later():\n    pass";
  const lines = pieces(program);
  assert.ok(lines[2].at(-1).scopes.includes("meta.embedded.block.rust"));
  assert.ok(lines[4].at(-1).scopes.includes("meta.embedded.block.rust"));
  assert.equal(scope(program, "later"), "entity.name.function");
});

test("every keyword of the compiler has a color", () => {
  const source = readFileSync(new URL("src/carnelian-rust/syntax/token.rs", ROOT), "utf-8");
  const list = source.match(/pub const KEYWORDS[^=]*= \[([^\]]*)\]/)[1];
  const words = [...list.matchAll(/"(\w+)"/g)].map((found) => found[1]);
  assert.ok(words.length > 40);

  const plain = words.filter((word) => /^(variable\.other|source|entity)/.test(scope(`x ${word}`, word)));
  assert.deepEqual(plain, []);
});

test("no text runs on after the end of an example", () => {
  const files = (folder) =>
    readdirSync(folder).flatMap((name) => {
      const path = join(folder, name);
      return statSync(path).isDirectory() ? files(path) : path.endsWith(".crn") ? [path] : [];
    });
  const examples = files(new URL("examples/", ROOT).pathname.replace(/^\/(?=[A-Z]:)/, ""));
  assert.ok(examples.length > 40);

  for (const path of examples) {
    const last = pieces(readFileSync(path, "utf-8").replaceAll("\r\n", "\n") + "\nend").at(-1);
    assert.deepEqual(last.map((one) => one.scope), ["variable.other"], path);
  }
});
