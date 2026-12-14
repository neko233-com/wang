/*!
 * wang-highlight.js v1.0.0 — zero-dependency Wang (.wang) syntax highlighter for the web.
 *
 *   <link rel="stylesheet" href="/assets/wang-highlight.css">
 *   <script src="/assets/wang-highlight.js" defer></script>
 *
 * Blocks are picked up automatically: <pre><code> ... </code></pre>
 * Opt in explicitly with data-lang="wang" / class="language-wang",
 * opt out with data-hl="off" (or class="term").
 *
 * Themes: vscode (default, Kotlin-in-VSCode palette), jetbrains (Darcula),
 * monokai, github. The palette follows Kotlin's semantic scopes: keyword,
 * control keyword, primitive type, class/type, function, builtin namespace,
 * annotation, string, escape, number, boolean, self, operator, punctuation.
 */
(function (global, factory) {
  "use strict";
  var api = factory(global);
  if (typeof module === "object" && module.exports) module.exports = api;
  if (global) global.WangHighlight = api;
})(typeof globalThis !== "undefined" ? globalThis : this, function (global) {
  "use strict";

  var DEFAULT_THEME = "vscode";
  var STORAGE_KEY = "wang.hl.theme.v1";
  var THEMES = [
    { id: "vscode", label: "VSCode Dark+ · Kotlin", note: "默认：VSCode 的 Kotlin 语义配色" },
    { id: "jetbrains", label: "JetBrains Darcula · Kotlin", note: "IntelliJ / Android Studio 经典 Darcula" },
    { id: "monokai", label: "Monokai", note: "高对比暖色，长时间盯着也稳" },
    { id: "github", label: "GitHub Dark", note: "GitHub 代码块配色" }
  ];
  var THEME_IDS = THEMES.map(function (t) { return t.id; });

  var KEYWORDS = {
    fn: 1, class: 1, struct: 1, interface: 1, implements: 1, import: 1, extern: 1,
    pub: 1, hot: 1, new: 1, async: 1, go: 1, let: 1, var: 1, const: 1,
    readonly: 1, enum: 1, trait: 1, type: 1, where: 1
  };
  var CONTROLS = {
    if: 1, else: 1, while: 1, for: 1, in: 1, break: 1, continue: 1, return: 1,
    await: 1, as: 1, match: 1, case: 1, default: 1
  };
  var TYPES = {
    void: 1, bool: 1, i8: 1, i16: 1, i32: 1, i64: 1, u8: 1, u16: 1, u32: 1, u64: 1,
    f32: 1, f64: 1, float: 1, float32: 1, float64: 1, double: 1,
    int: 1, int8: 1, int16: 1, int32: 1, int32x4: 1, int64: 1, uint: 1, uint8: 1, uint16: 1,
    uint32: 1, uint64: 1, byte: 1, bytes: 1, rune: 1, string: 1, json: 1, any: 1,
    List: 1, Map: 1, Set: 1, Queue: 1, ReadOnlyList: 1, ReadOnlyMap: 1, ReadOnlySet: 1
  };
  var BUILTINS = {
    io: 1, fs: 1, os: 1, env: 1, proc: 1, json: 1, yaml: 1, toml: 1, math: 1,
    time: 1, random: 1, net: 1, ws: 1, reflect: 1, list: 1, map: 1, set: 1,
    queue: 1, str: 1, log: 1, uuid: 1, crypto: 1, compress: 1, http: 1,
    Simd: 1, Io: 1, Bytes: 1, soa: 1, datetime: 1, cron: 1, cli: 1, stopwatch: 1, table: 1, redis: 1, cache: 1,
    guava: 1, dborm: 1, mysql: 1, gc: 1
  };
  var BUILTIN_FNS = { panic: 1, assert: 1, assert_eq: 1, assert_ne: 1 };
  var CONSTANTS = { true: 1, false: 1, none: 1, null: 1 };

  var CLASS_OF = {
    comment: "hl-com",
    str: "hl-str",
    escape: "hl-esc",
    num: "hl-num",
    kw: "hl-kw",
    ctl: "hl-ctl",
    type: "hl-type",
    cls: "hl-cls",
    fn: "hl-fn",
    ns: "hl-ns",
    ann: "hl-ann",
    prop: "hl-prop",
    bool: "hl-bool",
    self: "hl-self",
    op: "hl-op",
    punc: "hl-punc"
  };

  var MULTI_OPS = [
    "->", "..", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=",
    "%=", "=>", "::", "?.", "??", "++", "--"
  ];

  function isIdentStart(ch) {
    return (ch >= "a" && ch <= "z") || (ch >= "A" && ch <= "Z") || ch === "_";
  }
  function isIdentPart(ch) {
    return isIdentStart(ch) || (ch >= "0" && ch <= "9");
  }
  function isDigit(ch) {
    return ch >= "0" && ch <= "9";
  }
  function isSpace(ch) {
    return ch === " " || ch === "\t" || ch === "\n" || ch === "\r" || ch === "\f" || ch === "\v";
  }

  function push(out, type, value) {
    if (!value) return;
    out.push({ type: type, value: value });
  }

  function lastMeaningful(out) {
    for (var i = out.length - 1; i >= 0; i--) {
      if (out[i].type !== "ws") return out[i];
    }
    return null;
  }

  /* Find the delimiter matching the opener at `start` (strings skipped). */
  function matchingDelimiter(src, start) {
    var opener = src[start];
    var closer = opener === "(" ? ")" : opener === "[" ? "]" : "}";
    var depth = 0;
    var i = start;
    var n = src.length;
    while (i < n) {
      var ch = src[i];
      if (ch === '"' || ch === "'") {
        var quote = ch;
        i++;
        while (i < n) {
          if (src[i] === "\\") { i += 2; continue; }
          if (src[i] === quote) { i++; break; }
          i++;
        }
        continue;
      }
      if (ch === opener) depth++;
      else if (ch === closer) {
        depth--;
        if (depth === 0) return i;
      }
      i++;
    }
    return n;
  }

  function scanRawString(src, start, out) {
    var i = start + 1;
    var hashes = 0;
    while (src[i] === "#") { hashes++; i++; }
    if (src[i] !== '"') {
      push(out, "str", src.slice(start, i));
      return i;
    }
    var close = '"' + new Array(hashes + 1).join("#");
    var end = src.indexOf(close, i + 1);
    if (end < 0) end = src.length; else end += close.length;
    push(out, "str", src.slice(start, end));
    return end;
  }

  /* Quoted string, with "{expr}" interpolation tokenized recursively. */
  function scanString(src, start, out, depth) {
    var i = start + 1;
    var n = src.length;
    var buf = '"';
    function flush() {
      if (buf) { push(out, "str", buf); buf = ""; }
    }
    while (i < n) {
      var ch = src[i];
      if (ch === "\\") {
        flush();
        if (i + 1 < n) {
          push(out, "escape", src.slice(i, i + 2));
          i += 2;
        } else {
          push(out, "str", "\\");
          i++;
        }
        continue;
      }
      if (ch === '"') { buf += '"'; i++; break; }
      if (ch === "{" && depth < 2) {
        flush();
        var end = matchingDelimiter(src, i);
        push(out, "punc", "{");
        if (end > i + 1) {
          var inner = tokenize(src.slice(i + 1, end), depth + 1);
          for (var k = 0; k < inner.length; k++) out.push(inner[k]);
        }
        if (end < n) {
          push(out, "punc", "}");
          i = end + 1;
        } else {
          i = n;
        }
        continue;
      }
      buf += ch;
      i++;
    }
    flush();
    return i;
  }

  function scanAnnotation(src, start, out, depth) {
    var i = start + 1;
    var n = src.length;
    while (i < n && (isIdentPart(src[i]) || src[i] === ".")) i++;
    push(out, "ann", src.slice(start, i));
    var j = i;
    while (j < n && isSpace(src[j])) j++;
    if (src[j] !== "(") return i;
    var end = matchingDelimiter(src, j);
    push(out, "punc", "(");
    var inner = tokenize(src.slice(j + 1, end), depth + 1);
    /* "name = value" -> parameter */
    for (var k = 0; k < inner.length; k++) {
      if (inner[k].type === "id") {
        var m = k + 1;
        while (m < inner.length && inner[m].type === "ws") m++;
        if (m < inner.length && inner[m].value === "=") inner[k].type = "prop";
      }
    }
    for (var q = 0; q < inner.length; q++) out.push(inner[q]);
    if (end < n) {
      push(out, "punc", ")");
      return end + 1;
    }
    return n;
  }

  function tokenize(src, depth) {
    depth = depth || 0;
    var out = [];
    var i = 0;
    var n = src.length;

    while (i < n) {
      var ch = src[i];

      if (isSpace(ch)) {
        var wsEnd = i + 1;
        while (wsEnd < n && isSpace(src[wsEnd])) wsEnd++;
        push(out, "ws", src.slice(i, wsEnd));
        i = wsEnd;
        continue;
      }

      if (ch === "/" && src[i + 1] === "/") {
        var lineEnd = src.indexOf("\n", i);
        if (lineEnd < 0) lineEnd = n;
        push(out, "comment", src.slice(i, lineEnd));
        i = lineEnd;
        continue;
      }

      if (ch === "/" && src[i + 1] === "*") {
        var blockEnd = src.indexOf("*/", i + 2);
        blockEnd = blockEnd < 0 ? n : blockEnd + 2;
        push(out, "comment", src.slice(i, blockEnd));
        i = blockEnd;
        continue;
      }

      if (ch === "r" && (src[i + 1] === '"' || (src[i + 1] === "#" && src[i + 2] === '"'))) {
        i = scanRawString(src, i, out);
        continue;
      }

      if (ch === '"') {
        i = scanString(src, i, out, depth);
        continue;
      }

      if (ch === "@") {
        i = scanAnnotation(src, i, out, depth);
        continue;
      }

      if (isDigit(ch)) {
        var m = /^(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d[\d_]*)?)/.exec(src.slice(i));
        push(out, "num", m[0]);
        i += m[0].length;
        continue;
      }

      if (isIdentStart(ch)) {
        var wordEnd = i + 1;
        while (wordEnd < n && isIdentPart(src[wordEnd])) wordEnd++;
        var word = src.slice(i, wordEnd);
        var prev = lastMeaningful(out);
        var next = wordEnd;
        while (next < n && isSpace(src[next])) next++;
        var nextCh = next < n ? src[next] : "";
        var type = "id";

        if (prev && prev.value === "." && nextCh === "(") type = "fn";
        else if (prev && prev.value === ".") type = "prop";
        else if (CONSTANTS[word]) type = "bool";
        else if (word === "self" || word === "this") type = "self";
        else if (CONTROLS[word]) type = "ctl";
        else if (KEYWORDS[word]) type = "kw";
        else if (TYPES[word]) type = "type";
        else if (BUILTIN_FNS[word]) type = "fn";
        else if (prev && prev.value === "fn") type = "fn";
        else if (prev && (prev.value === "class" || prev.value === "struct" || prev.value === "interface" || prev.value === "enum" || prev.value === "trait")) type = "cls";
        else if (prev && prev.value === "new") type = "type";
        else if (BUILTINS[word] && nextCh === ".") type = "ns";
        else if (nextCh === "(") type = "fn";
        else if (nextCh === ":" && src[next + 1] !== ":") type = "prop";
        else if (word.charAt(0) >= "A" && word.charAt(0) <= "Z") type = "cls";

        push(out, type, word);
        i = wordEnd;
        continue;
      }

      if (ch === "`") {
        /* raw identifier just in case */
        var tick = src.indexOf("`", i + 1);
        tick = tick < 0 ? n : tick + 1;
        push(out, "id", src.slice(i, tick));
        i = tick;
        continue;
      }

      var matchedOp = null;
      for (var o = 0; o < MULTI_OPS.length; o++) {
        if (src.startsWith(MULTI_OPS[o], i)) { matchedOp = MULTI_OPS[o]; break; }
      }
      if (matchedOp) {
        push(out, "op", matchedOp);
        i += matchedOp.length;
        continue;
      }

      if ("+-*/%=<>!&|^~?".indexOf(ch) >= 0) {
        push(out, "op", ch);
        i++;
        continue;
      }

      if (",;:.()[]{}".indexOf(ch) >= 0) {
        push(out, "punc", ch);
        i++;
        continue;
      }

      push(out, "punc", ch);
      i++;
    }

    return out;
  }

  function escapeHtml(text) {
    return String(text).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c];
    });
  }

  function wrap(type, text) {
    var cls = CLASS_OF[type];
    if (!cls) return escapeHtml(text);
    return '<span class="' + cls + '">' + escapeHtml(text) + "</span>";
  }

  function render(tokens, options) {
    options = options || {};
    var lines = [[]];
    for (var t = 0; t < tokens.length; t++) {
      var token = tokens[t];
      var parts = token.value.split("\n");
      for (var p = 0; p < parts.length; p++) {
        if (p > 0) lines.push([]);
        if (parts[p]) lines[lines.length - 1].push({ type: token.type, text: parts[p] });
      }
    }
    if (lines.length > 1 && lines[lines.length - 1].length === 0) lines.pop();

    var numbered = !!options.lineNumbers;
    var html = "";
    for (var l = 0; l < lines.length; l++) {
      if (l > 0) html += "\n";
      if (numbered) html += '<span class="ln">' + (l + 1) + "</span>";
      for (var s = 0; s < lines[l].length; s++) {
        html += wrap(lines[l][s].type, lines[l][s].text);
      }
    }
    return html;
  }

  function highlight(code, options) {
    return render(tokenize(String(code == null ? "" : code)), options);
  }

  function looksLikeWang(source) {
    var src = String(source || "");
    if (!src || src.length > 400000) return false;
    var score = 0;
    if (/\bfn\s+[A-Za-z_]\w*\s*\(/.test(src)) score += 3;
    if (/\bclass\s+[A-Za-z_]\w*/.test(src)) score += 2;
    if (/\binterface\s+[A-Za-z_]\w*/.test(src)) score += 2;
    if (/\b(let|var|hot\s+var)\s+[A-Za-z_]\w*/.test(src)) score += 2;
    if (/\bimport\s+["A-Za-z_]/.test(src)) score += 2;
    if (/\b(return|if|while|for|await)\b/.test(src)) score += 1;
    if (/;\s*(?:\/\/[^\n]*)?$/m.test(src)) score += 1;
    if (/->/.test(src)) score += 1;
    if (/\b(io|list|map|set|json|time|net|math|str|log)\.\w+\s*\(/.test(src)) score += 1;
    if (/^\s*(?:\$|>|PS>|[A-Za-z]:\\|\/\/\s*wang\.toml)/m.test(src)) score -= 1;
    if (/\b(?:curl|wget|irm|Invoke-WebRequest|winget|choco|brew|apt-get|sudo|powershell|cmd\.exe|cargo|git|npm|pnpm|yarn|docker|kubectl)\b/.test(src)) score -= 2;
    if (/^\s*#!/.test(src)) score -= 3;
    if (/^\s*[\[{][\s\S]*[\]}]\s*$/.test(src) && !/\bfn\b/.test(src)) score -= 2;
    return score >= 2;
  }

  var currentTheme = DEFAULT_THEME;

  function readStoredTheme() {
    try {
      if (global.location && global.URLSearchParams) {
        var param = new URLSearchParams(global.location.search).get("hl");
        if (param && THEME_IDS.indexOf(param) >= 0) return param;
      }
    } catch (err) { /* ignore */ }
    try {
      var stored = global.localStorage && global.localStorage.getItem(STORAGE_KEY);
      if (stored && THEME_IDS.indexOf(stored) >= 0) return stored;
    } catch (err) { /* storage blocked */ }
    return DEFAULT_THEME;
  }

  function setTheme(id, persist) {
    if (THEME_IDS.indexOf(id) < 0) id = DEFAULT_THEME;
    currentTheme = id;
    if (typeof document !== "undefined") {
      document.documentElement.setAttribute("data-hl-theme", id);
      try {
        if (persist !== false && global.localStorage) global.localStorage.setItem(STORAGE_KEY, id);
        document.dispatchEvent(new CustomEvent("wang:hl-theme", { detail: { theme: id } }));
      } catch (err) { /* ignore */ }
    }
    return id;
  }

  function getTheme() {
    return currentTheme;
  }

  function skipBlock(pre) {
    if (pre.getAttribute("data-hl") === "off") return true;
    if (pre.closest && pre.closest('[data-hl="off"]')) return true;
    if (pre.classList.contains("term") || pre.classList.contains("reload-term") || pre.classList.contains("terminal")) return true;
    if (pre.id === "output" || pre.id === "terminalLines") return true;
    if (pre.querySelector('[class^="t-"], [class*=" t-"]')) return true;
    return false;
  }

  function highlightBlock(pre) {
    if (!pre || pre.getAttribute("data-hl-done") === "1" || skipBlock(pre)) return false;
    var code = pre.querySelector("code") || pre;
    var clone = code.cloneNode(true);
    var numbers = clone.querySelectorAll(".ln");
    for (var i = 0; i < numbers.length; i++) numbers[i].parentNode.removeChild(numbers[i]);
    var src = clone.textContent;
    var lang = String(code.getAttribute("data-lang") || pre.getAttribute("data-lang") || "").toLowerCase();
    var explicit = lang === "wang" ||
      /(^|\s)language-wang(\s|$)/.test(code.className) ||
      /(^|\s)language-wang(\s|$)/.test(pre.className) ||
      pre.getAttribute("data-hl") === "wang";
    if (!explicit && !looksLikeWang(src)) return false;
    var lineNumbers = pre.getAttribute("data-ln") === "true" || !!pre.querySelector(".ln");
    code.innerHTML = highlight(src, { lineNumbers: lineNumbers });
    code.classList.add("hl-wang");
    pre.classList.add("hl-wang");
    pre.setAttribute("data-hl-done", "1");
    pre.setAttribute("data-hl", "wang");
    if (lineNumbers) pre.setAttribute("data-ln", "true");
    return true;
  }

  function apply(root) {
    if (typeof document === "undefined") return 0;
    var scope = root || document;
    var blocks = scope.querySelectorAll("pre");
    var count = 0;
    for (var i = 0; i < blocks.length; i++) {
      if (highlightBlock(blocks[i])) count++;
    }
    return count;
  }

  function mountPicker() {
    if (typeof document === "undefined") return null;
    if (!document.querySelector("pre.hl-wang")) return null;
    var old = document.getElementById("wangHlDock");
    if (old && old.parentNode) old.parentNode.removeChild(old);

    var dock = document.createElement("div");
    dock.id = "wangHlDock";
    dock.className = "hl-dock";

    var label = document.createElement("span");
    label.className = "hl-dock-label";
    label.textContent = "HL";
    dock.appendChild(label);

    var select = document.createElement("select");
    select.className = "hl-select";
    select.setAttribute("aria-label", "代码高亮主题");
    select.title = "代码高亮主题";
    for (var i = 0; i < THEMES.length; i++) {
      var option = document.createElement("option");
      option.value = THEMES[i].id;
      option.textContent = THEMES[i].label;
      option.title = THEMES[i].note;
      select.appendChild(option);
    }
    select.value = currentTheme;
    select.addEventListener("change", function () { setTheme(select.value); });
    document.addEventListener("wang:hl-theme", function (event) {
      if (event && event.detail && event.detail.theme) select.value = event.detail.theme;
    });
    dock.appendChild(select);

    document.body.appendChild(dock);
    return dock;
  }

  function boot() {
    apply(document);
    mountPicker();
  }

  if (typeof document !== "undefined") {
    currentTheme = readStoredTheme();
    if (currentTheme !== DEFAULT_THEME) setTheme(currentTheme, false);
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
    else boot();
  }

  return {
    version: "1.0.0",
    defaultTheme: DEFAULT_THEME,
    themes: THEMES,
    tokenize: tokenize,
    highlight: highlight,
    render: render,
    looksLikeWang: looksLikeWang,
    apply: apply,
    highlightBlock: highlightBlock,
    setTheme: setTheme,
    getTheme: getTheme,
    mountPicker: mountPicker
  };
});
