---
title: Inside the `just` language server
date: 2026-12-09
---

```{=html}
<style>
  .jl-figure { margin: 2rem 0; overflow-x: auto; }
  .jl-figure figcaption { margin-top: 0.6rem; font-size: 0.8rem; color: var(--light-black); text-align: center; }
  .jl-diagram { display: block; width: 100%; min-width: 520px; max-width: 650px; height: auto; margin: 0 auto; }
  .jl-diagram text { fill: var(--black); font-family: 'Inter', sans-serif; font-size: 14px; }
  .jl-diagram .jl-name { font-weight: 600; }
  .jl-diagram .jl-mono { font-family: 'Fira Code', monospace; font-size: 12.5px; }
  .jl-diagram .jl-glyph { font-family: 'Fira Code', monospace; font-size: 20px; }
  .jl-diagram .jl-note { fill: var(--light-black); font-size: 12.5px; font-weight: 400; }
  .jl-diagram .jl-box { fill: var(--dark-white); stroke: var(--cyan); stroke-width: 1.5; }
  .jl-diagram .jl-frame { fill: none; stroke: var(--cyan); stroke-width: 1.5; }
  .jl-diagram .jl-accent { stroke: #55b5db; stroke-width: 2; }
  .jl-diagram .jl-lit { fill: #55b5db; fill-opacity: 0.25; stroke: #55b5db; stroke-width: 1.5; }
  .jl-diagram .jl-hot { fill: #cd3f45; }
  .jl-diagram .jl-line { stroke: var(--light-black); stroke-width: 1.5; fill: none; }
  .jl-diagram .jl-rule { stroke: var(--cyan); stroke-width: 1; fill: none; }
  .jl-diagram .jl-dashed { stroke-dasharray: 5 4; }
  .jl-diagram .jl-head { fill: var(--light-black); }
</style>
```

[`just-lsp`](https://github.com/terror/just-lsp){target="_blank"} is a
[language server](https://microsoft.github.io/language-server-protocol/){target="_blank"}
for [`just`](https://github.com/casey/just){target="_blank"}, the command runner I've used
in nearly every project for years. It gives any editor with an LSP client
completions, hover docs, go to definition, find references, rename, formatting,
semantic highlighting, and diagnostics from 61 rules.

<img alt="just-lsp in Neovim" src="https://raw.githubusercontent.com/terror/just-lsp/master/screenshot.png" />

The `just` language has variables, functions, imports, modules, and over a
hundred builtins. Editor support for it was mostly syntax highlighting, so you
found out about a misspelled dependency when the recipe failed to run.

I started the project in February 2022, got as far as document syncing and a
test harness, and then didn't touch it for three years. In March 2025 I threw
most of that away and started over with a tree-sitter parser. Today it's about
40,000 lines of Rust, more than half of them in about a thousand tests.

The server has one lock around its workspace and no incremental analysis. Each
edit rebuilds every project that contains the edited file. Across a sample of
about 3,500 justfiles from GitHub, the median edit takes 0.75 ms.

This post goes through the server's parts in the order an edit reaches them. If
you'd rather try it first, the
[playground](https://www.just-lsp.systems/playground){target="_blank"} runs the
same analysis in the browser.

### Contents

- [The protocol](#the-protocol)
- [The server](#the-server)
- [Parsing](#parsing)
- [Three ways to count](#three-ways-to-count)
- [From syntax to semantics](#from-syntax-to-semantics)
- [Projects](#projects)
- [Which definition wins?](#which-definition-wins)
- [Names](#names)
- [Rules](#rules)
- [Cycles](#cycles)
- [One file, many projects](#one-file-many-projects)
- [Everything else](#everything-else)
- [Outside the editor](#outside-the-editor)
- [Testing](#testing)
- [What's next](#whats-next)

### The protocol

Say you type `test: buld` in a justfile, misspelling `build`. A moment later
`buld` gets a red underline and the message "Recipe `buld` not found. Did you
mean `build`?"

Both the keystroke and the underline travel as messages in the Language Server
Protocol. The editor starts the server as a child process, and the two exchange
JSON-RPC messages over stdin and stdout.

Messages come in two kinds. Notifications such as `textDocument/didOpen`,
`didChange`, and `didClose` tell the server what the user is doing and get no
reply. Requests such as `textDocument/hover` and `textDocument/definition` ask a
question, and the editor waits for the answer.

The server can also send messages on its own. The main one is
`textDocument/publishDiagnostics`, the source of the squiggly underlines.

When the connection opens, the server lists the features it supports and the
editor turns them on. Every editor speaks the same protocol, so one server works
in all of them.

`just-lsp` is built on
[`tower-lsp`](https://github.com/ebkalderon/tower-lsp){target="_blank"}, which
handles message framing and dispatch and leaves you a trait to implement, with
one async method per message type.

The `buld` edit arrives as a `didChange`, passes through five stages inside the
server, and leaves as a `publishDiagnostics`. Most of this post takes those
stages in order, some of them over more than one section:

```{=html}
<figure class="jl-figure">
<svg class="jl-diagram" viewBox="0 0 650 400" role="img" aria-label="One edit moving from the editor through the server and back" xmlns="http://www.w3.org/2000/svg">
  <defs><marker id="jl-m1" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" class="jl-head"/></marker></defs>
  <rect x="10" y="44" width="100" height="316" rx="8" class="jl-box"/><text x="60" y="207" text-anchor="middle" class="jl-name">Editor</text>
  <rect x="255" y="10" width="385" height="380" rx="10" class="jl-frame"/><text x="270" y="31" text-anchor="start" class="jl-note">just-lsp</text>
  <rect x="270" y="44" width="150" height="44" rx="8" class="jl-box"/><text x="345" y="71" text-anchor="middle" class="jl-name">Server</text>
  <text x="434" y="71" text-anchor="start" class="jl-note">takes the write lock</text>
  <line x1="345" y1="88" x2="345" y2="110" class="jl-line" marker-end="url(#jl-m1)"/>
  <rect x="270" y="112" width="150" height="44" rx="8" class="jl-box"/><text x="345" y="139" text-anchor="middle" class="jl-name">Document</text>
  <text x="434" y="139" text-anchor="start" class="jl-note">edits rope, reparses tree</text>
  <line x1="345" y1="156" x2="345" y2="178" class="jl-line" marker-end="url(#jl-m1)"/>
  <rect x="270" y="180" width="150" height="44" rx="8" class="jl-box"/><text x="345" y="207" text-anchor="middle" class="jl-name">Project</text>
  <text x="434" y="207" text-anchor="start" class="jl-note">rebuilds from the root</text>
  <line x1="345" y1="224" x2="345" y2="246" class="jl-line" marker-end="url(#jl-m1)"/>
  <rect x="270" y="248" width="150" height="44" rx="8" class="jl-box"/><text x="345" y="275" text-anchor="middle" class="jl-name">ModuleView</text>
  <text x="434" y="275" text-anchor="start" class="jl-note">resolves names in scope</text>
  <line x1="345" y1="292" x2="345" y2="314" class="jl-line" marker-end="url(#jl-m1)"/>
  <rect x="270" y="316" width="150" height="44" rx="8" class="jl-box jl-accent"/><text x="345" y="343" text-anchor="middle" class="jl-name">Analyzer</text>
  <text x="434" y="343" text-anchor="start" class="jl-note">runs 61 rules</text>
  <line x1="110" y1="66" x2="268" y2="66" class="jl-line" marker-end="url(#jl-m1)"/>
  <text x="183" y="58" text-anchor="middle" class="jl-mono">didChange</text>
  <text x="183" y="84" text-anchor="middle" class="jl-note">test: buld</text>
  <text x="183" y="200" text-anchor="middle" class="jl-note">JSON-RPC</text>
  <text x="183" y="216" text-anchor="middle" class="jl-note">over stdio</text>
  <line x1="270" y1="338" x2="112" y2="338" class="jl-line" marker-end="url(#jl-m1)"/>
  <text x="183" y="330" text-anchor="middle" class="jl-mono">publishDiagnostics</text>
  <text x="183" y="356" text-anchor="middle" class="jl-note">Recipe buld not found</text>
</svg>
<figcaption>One edit, end to end. Every <code>didChange</code> runs the whole pipeline. The edited file gets a <code>publishDiagnostics</code>, and so does any other file whose diagnostics changed.</figcaption>
</figure>
```

### The server

The `didChange` lands in `Server`, which keeps very little state:

```rust
pub(crate) struct Server {
  client: Client,
  diagnostics: Mutex<BTreeMap<lsp::Url, lsp::PublishDiagnosticsParams>>,
  executor: Executor,
  initialized: AtomicBool,
  watch_files: AtomicBool,
  workspace: RwLock<Workspace>,
}
```

Almost all of that state is in the `Workspace`, which holds the documents and
the projects built from them and sits behind a single `RwLock`. Requests like
hover and definition take the read lock.

Notifications that change state go through a helper that takes the write lock,
runs a closure, and republishes diagnostics unless the closure reports that
nothing changed:

```rust
async fn update(
  &self,
  f: impl FnOnce(&mut Workspace) -> Result<bool, just_lsp::Error>,
) {
  let result = f(&mut *self.workspace.write().await);

  if matches!(result, Ok(false)) {
    return;
  }

  self.publish_diagnostics().await;

  if let Err(error) = result {
    // log the error to the client
  }
}
```

With that, `did_change` comes down to one call:

```rust
self.update(|workspace| workspace.change(params)).await;
```

One lock around everything is crude, but justfiles are small and the lock is
rarely held for long, so I haven't needed anything finer.

`publish_diagnostics` recomputes diagnostics for every file in the workspace and
compares them with the last set it sent, which is what the `diagnostics` field
holds. Unchanged files are skipped. A file that no longer has any diagnostics
gets an empty list, which is how a diagnostic disappears once you delete the
import that caused it.

Messages for open files also carry the document's version number, so the editor
can discard diagnostics for text the user has since changed.

### Parsing

The edit goes first to a `Document`, which holds one file's text and its syntax
tree.

`just` has its own parser, which stops at the first error. That makes sense for
a tool that's about to run commands. In an editor, the file is broken most of
the time you're typing, and the server still has to answer questions about the
rest of it.

So `just-lsp` parses with
[tree-sitter](https://tree-sitter.github.io/tree-sitter/){target="_blank"}. On a syntax
error, tree-sitter inserts an `ERROR` node and keeps going, so the rest of the
file still gets a usable tree. It also reparses incrementally: given the byte
range that changed, it reuses the subtrees the edit didn't touch.

The grammar started as the community
[`tree-sitter-just`](https://github.com/IndianBoy42/tree-sitter-just){target="_blank"} by
Anshuman Medhi, Trevor Gross, and Amaan Qureshi. I vendored it in March 2025,
and `build.rs` compiles the generated C parser into the binary with `cc`. Much
of the work since has been making it accept exactly what `just` accepts, and
the 0.13.0 changelog has entries like these:

- Match just for CRLF and unpaired carriage returns
- Match just for item line endings and indentation
- Match just for sigil-only recipe lines and brace runs
- Parse NUL bytes in strings, comments, and shebangs
- Reject chained comparisons and repeated `&&` in the grammar

Whenever the two disagree I change the grammar, even when `just`'s behavior
looks odd.

### Three ways to count

An incremental reparse needs the edit as a byte range, and the editor doesn't
count in bytes.

The most important file in the project might be
[`rope_ext.rs`](https://github.com/terror/just-lsp/blob/master/src/rope_ext.rs){target="_blank"},
and all it does is convert between three ways of counting characters.

LSP positions are a line and a column, with the column counted in UTF-16 code
units. That's how JavaScript strings work, and LSP came out of VS Code. (Since
3.17, client and server can negotiate another encoding, but UTF-16 is the only
one every client must support, and the only one `just-lsp` speaks.)

The document text lives in a
[Ropey](https://github.com/cessen/ropey){target="_blank"} rope, a tree-shaped
string that makes edits in the middle of a buffer cheap. Ropey indexes by
`char`. Tree-sitter wants byte offsets, plus a `Point` whose column is also in
bytes.

On ASCII text the three agree. One emoji is enough to pull them apart:

```{=html}
<figure class="jl-figure">
<svg class="jl-diagram" viewBox="0 0 650 236" role="img" aria-label="The string 😀 foo measured in UTF-16 code units, chars, and bytes" xmlns="http://www.w3.org/2000/svg">
  <text x="234" y="30" text-anchor="middle" class="jl-glyph">😀</text>
  <text x="364" y="30" text-anchor="middle" class="jl-glyph">␣</text>
  <text x="416" y="30" text-anchor="middle" class="jl-glyph">f</text>
  <text x="468" y="30" text-anchor="middle" class="jl-glyph">o</text>
  <text x="520" y="30" text-anchor="middle" class="jl-glyph">o</text>
  <text x="0" y="66" text-anchor="start" class="jl-name">UTF-16 units</text><text x="0" y="83" text-anchor="start" class="jl-note">LSP</text><rect x="130" y="50" width="104" height="38" class="jl-box"/><text x="182" y="74" text-anchor="middle" class="jl-mono">0</text><rect x="234" y="50" width="104" height="38" class="jl-box"/><text x="286" y="74" text-anchor="middle" class="jl-mono">1</text><rect x="338" y="50" width="52" height="38" class="jl-box"/><text x="364" y="74" text-anchor="middle" class="jl-mono">2</text><rect x="390" y="50" width="52" height="38" class="jl-lit"/><text x="416" y="74" text-anchor="middle" class="jl-mono">3</text><rect x="442" y="50" width="52" height="38" class="jl-lit"/><text x="468" y="74" text-anchor="middle" class="jl-mono">4</text><rect x="494" y="50" width="52" height="38" class="jl-lit"/><text x="520" y="74" text-anchor="middle" class="jl-mono">5</text><text x="562" y="74" text-anchor="start" class="jl-note">6 units</text>
  <text x="0" y="128" text-anchor="start" class="jl-name">chars</text><text x="0" y="145" text-anchor="start" class="jl-note">Ropey</text><rect x="130" y="112" width="208" height="38" class="jl-box"/><text x="234" y="136" text-anchor="middle" class="jl-mono">0</text><rect x="338" y="112" width="52" height="38" class="jl-box"/><text x="364" y="136" text-anchor="middle" class="jl-mono">1</text><rect x="390" y="112" width="52" height="38" class="jl-lit"/><text x="416" y="136" text-anchor="middle" class="jl-mono">2</text><rect x="442" y="112" width="52" height="38" class="jl-lit"/><text x="468" y="136" text-anchor="middle" class="jl-mono">3</text><rect x="494" y="112" width="52" height="38" class="jl-lit"/><text x="520" y="136" text-anchor="middle" class="jl-mono">4</text><text x="562" y="136" text-anchor="start" class="jl-note">5 chars</text>
  <text x="0" y="190" text-anchor="start" class="jl-name">bytes</text><text x="0" y="207" text-anchor="start" class="jl-note">tree-sitter</text><rect x="130" y="174" width="52" height="38" class="jl-box"/><text x="156" y="198" text-anchor="middle" class="jl-mono">0</text><rect x="182" y="174" width="52" height="38" class="jl-box"/><text x="208" y="198" text-anchor="middle" class="jl-mono">1</text><rect x="234" y="174" width="52" height="38" class="jl-box"/><text x="260" y="198" text-anchor="middle" class="jl-mono">2</text><rect x="286" y="174" width="52" height="38" class="jl-box"/><text x="312" y="198" text-anchor="middle" class="jl-mono">3</text><rect x="338" y="174" width="52" height="38" class="jl-box"/><text x="364" y="198" text-anchor="middle" class="jl-mono">4</text><rect x="390" y="174" width="52" height="38" class="jl-lit"/><text x="416" y="198" text-anchor="middle" class="jl-mono">5</text><rect x="442" y="174" width="52" height="38" class="jl-lit"/><text x="468" y="198" text-anchor="middle" class="jl-mono">6</text><rect x="494" y="174" width="52" height="38" class="jl-lit"/><text x="520" y="198" text-anchor="middle" class="jl-mono">7</text><text x="562" y="198" text-anchor="start" class="jl-note">8 bytes</text>
</svg>
<figcaption>The same text measured three ways. The highlighted cells are <code>foo</code>, which starts at a different offset in each.</figcaption>
</figure>
```

Mistakes here usually don't crash, and on ASCII text they don't show at all. A
diagnostic underlines the wrong token, or a rename edits a range that's off by
one, and everything after the bad conversion stays shifted until the file is
reopened.

An incoming change gives its range as UTF-16 positions. `build_edit` converts
them to `char` offsets for editing the rope, and to byte offsets and points for
tree-sitter's `InputEdit`:

```rust
fn build_edit<'a>(
  &self,
  change: &'a lsp::TextDocumentContentChangeEvent,
) -> Edit<'a> {
  let text = change.text.as_str();

  let text_end_bytes = text.len();

  let range = change.range.unwrap_or_else(|| lsp::Range {
    start: self.byte_to_lsp_position(0),
    end: self.byte_to_lsp_position(self.len_bytes()),
  });

  let (start, old_end) = (
    self.lsp_position_to_position(range.start),
    self.lsp_position_to_position(range.end),
  );

  let input_edit = InputEdit {
    new_end_byte: start.byte + text_end_bytes,
    new_end_position: start.point.advance(text.point_delta()),
    old_end_byte: old_end.byte,
    old_end_position: old_end.point,
    start_byte: start.byte,
    start_position: start.point,
  };

  Edit {
    end_char: old_end.char,
    input_edit,
    start_char: start.char,
    text,
  }
}
```

Applying the changes is a short loop in `Document`, followed by an incremental
reparse:

```rust
for change in content_changes {
  let edit = self.content.build_edit(&change);

  self.content.apply_edit(&edit);

  self.tree.edit(&edit.input_edit);
}

self.parse()?;
```

Most conversions go through the `RopeExt` trait in that one file, which is also
where most of the edge cases are tested. A position inside a surrogate pair maps
to the `char` that contains it.

A column past the end of a line is clamped to just before the line break, which
also lets a client send `u32::MAX` to mean "end of line". Bare carriage returns
and Unicode line separators have their own tests.

### From syntax to semantics

Tree-sitter produces a concrete syntax tree. For this recipe:

```just
build target='debug': test
  cargo build --profile {{target}}
```

the tree looks like this:

```
(source_file
  (recipe
    (recipe_header
      name: (identifier)
      (parameters
        (parameter
          name: (identifier)
          default: (value (string))))
      (dependencies
        (dependency name: (identifier))))
    (recipe_body
      (recipe_line
        (text)
        (interpolation
          (expression (value (identifier))))))))
```

That's fine for highlighting and folding, but answering something like "which
recipes does this file define, and what do they depend on?" means walking a lot
of nodes.
[`Document`](https://github.com/terror/just-lsp/blob/master/src/document.rs){target="_blank"}
wraps the walking in methods like `recipes()`, `variables()`, `functions()`,
`imports()`, `modules()`, `settings()`, and `attributes()`. They return typed
values, and each value remembers its source range.

Code that does need the raw tree uses a small CSS-like selector language through
[`NodeExt`](https://github.com/terror/just-lsp/blob/master/src/node_ext.rs){target="_blank"},
where a leading `^` matches direct children only. This doc test selects a
recipe's name and checks what it resolves to:

```rust
let document = Document::from("foo:\n");

let resolver = Resolver::new(&document);

let root = document.tree.root_node();

let identifier = root.find("recipe_header > identifier").unwrap();

assert!(matches!(
  resolver.resolve_symbol(&identifier),
  Some(Symbol::Recipe(recipe)) if recipe.name.value == "foo",
));
```

The syntax tree is updated incrementally, and almost nothing after it is. Each
change rebuilds every project that contains the edited file, and with it the
table of which definition wins, what each name refers to, and every diagnostic.

Rebuilding a whole project is hard to get wrong, and so far it has been cheap
enough. In the GitHub sample the median justfile is 42 lines, and on my M2 Pro
98% of the files go from an edit to fresh diagnostics in 17 ms or less. (The
clock runs from a `didChange` that adds or removes one recipe to the
`publishDiagnostics` that answers it.)

The cost grows roughly linearly with the number of lines the server re-analyzes,
typically 9 to 27 ms per 1,000. In a large multi-file project that is the whole
project, and an edit to a small file can take over 100 ms. More on that at the
end.

### Projects

A justfile can `import` other files, which merges their recipes and variables
into the importer. It can also declare modules with `mod`. A module gets a scope
of its own, and its recipes are run as `just docs build`. Any of these files may
be open in the editor with unsaved changes, or exist only on disk.

[`DocumentStore`](https://github.com/terror/just-lsp/blob/master/src/document_store.rs){target="_blank"}
holds every document the server knows about and tracks which are open. An open
buffer takes precedence over the file on disk. When the buffer is closed, the
store reads the file from disk again and any unsaved changes are gone, the same
as in the editor.

If the client supports it, the server also registers file watchers for `*.just`,
justfiles, and `just-lsp.toml`, to notice changes made outside the editor, such
as a `git checkout`.

A project is a root justfile plus every file it reaches through imports and
modules.
[`ProjectLoader`](https://github.com/terror/just-lsp/blob/master/src/project_loader.rs){target="_blank"}
builds one by starting at the root and walking depth-first:

```rust
fn visit(&mut self, uri: &lsp::Url) {
  let dependencies = self.documents.dependencies(uri).unwrap_or_default();

  self.dependencies.insert(uri.clone(), dependencies.clone());

  self.ancestors.push(uri.clone());

  for dependency in dependencies {
    let ProjectDependencyTarget::Path(target) = &dependency.target else {
      continue;
    };

    if self.ancestors.contains(target) {
      self
        .circular_dependencies
        .entry(uri.clone())
        .or_default()
        .push(dependency);

      continue;
    }

    if self.dependencies.contains_key(target) {
      continue;
    }

    if self.documents.load(target).is_err() {
      if !dependency.optional {
        warn!(%target, "failed to read dependency");
      }

      continue;
    }

    self.visit(target);
  }

  self.ancestors.pop();
}
```

`ancestors` is the path from the root to the current file. An import or `mod`
that points back at a file on that path is circular. The loader records it and
moves on, and the `circular-import` rule reports it later.

A file already reached by another path is skipped, which is why `shared.just`
below is loaded once even though two files import it. A missing optional import
(`import? 'local.just'`) is skipped without a warning.

```{=html}
<figure class="jl-figure">
<svg class="jl-diagram" viewBox="0 0 650 300" role="img" aria-label="A project graph with a diamond import and a module" xmlns="http://www.w3.org/2000/svg">
  <defs><marker id="jl-m3" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" class="jl-head"/></marker></defs>
  <line x1="0" y1="86" x2="455" y2="86" class="jl-rule jl-dashed"/>
  <line x1="0" y1="172" x2="455" y2="172" class="jl-rule jl-dashed"/>
  <text x="0" y="48" text-anchor="start" class="jl-note">depth 0</text>
  <text x="0" y="134" text-anchor="start" class="jl-note">depth 1</text>
  <text x="0" y="220" text-anchor="start" class="jl-note">depth 2</text>
  <rect x="205" y="22" width="130" height="42" rx="8" class="jl-box jl-accent"/><text x="270" y="48" text-anchor="middle" class="jl-name">justfile</text>
  <rect x="110" y="108" width="130" height="42" rx="8" class="jl-box"/><text x="175" y="134" text-anchor="middle" class="jl-name">build.just</text>
  <rect x="300" y="108" width="130" height="42" rx="8" class="jl-box"/><text x="365" y="134" text-anchor="middle" class="jl-name">deploy.just</text>
  <rect x="205" y="194" width="130" height="42" rx="8" class="jl-box"/><text x="270" y="220" text-anchor="middle" class="jl-name">shared.just</text>
  <line x1="245" y1="64" x2="192" y2="106" class="jl-line" marker-end="url(#jl-m3)"/>
  <line x1="295" y1="64" x2="348" y2="106" class="jl-line" marker-end="url(#jl-m3)"/>
  <line x1="192" y1="150" x2="245" y2="192" class="jl-line" marker-end="url(#jl-m3)"/>
  <line x1="348" y1="150" x2="295" y2="192" class="jl-line" marker-end="url(#jl-m3)"/>
  <path d="M335 43 H575 V106" class="jl-line jl-dashed" marker-end="url(#jl-m3)"/>
  <rect x="510" y="108" width="130" height="42" rx="8" class="jl-box jl-dashed"/><text x="575" y="134" text-anchor="middle" class="jl-name">docs.just</text>
  <text x="575" y="170" text-anchor="middle" class="jl-note">own scope</text>
  <line x1="0" y1="278" x2="34" y2="278" class="jl-line" marker-end="url(#jl-m3)"/>
  <text x="42" y="282" text-anchor="start" class="jl-note">import</text>
  <line x1="110" y1="278" x2="144" y2="278" class="jl-line jl-dashed" marker-end="url(#jl-m3)"/>
  <text x="152" y="282" text-anchor="start" class="jl-note">mod</text>
  <rect x="206" y="269" width="18" height="18" rx="4" class="jl-box jl-accent"/>
  <text x="232" y="282" text-anchor="start" class="jl-note">root</text>
</svg>
<figcaption>A project with a diamond import and a module. <code>shared.just</code> is reached twice but loaded once. <code>docs.just</code> is a module, so it has a scope of its own and starts again at depth 0.</figcaption>
</figure>
```

A second pass, `ImportScope`, walks imports only, once from the root and once
from each module. It records the order the files are reached in and each file's
load depth, the number of imports on the path that first reaches it. The root's
walk gives the depths 0, 1, and 2 in the figure. The next section uses both the
order and the depth.

All of this loading happens inside the `workspace.change` that `did_change`
called in [The server](#the-server). It applies the edit to the document, with
the loop from [Three ways to count](#three-ways-to-count), and then rebuilds
every project that includes the file:

```rust
pub fn change(
  &mut self,
  params: lsp::DidChangeTextDocumentParams,
) -> Result<bool> {
  let uri = &params.text_document.uri;

  if !self.documents.is_open(uri) {
    return Ok(false);
  }

  let roots = self.affected_roots(uri);

  self.documents.change(params)?;

  self.load_projects(roots, false)?;

  Ok(true)
}
```

Projects with no open documents are dropped, and closed documents that no
remaining project uses are evicted.

`change` returns `true`, so `update` calls `publish_diagnostics`. The last two
stages, `ModuleView` and `Analyzer`, run from there under the read lock.

### Which definition wins?

Once a project spans several files, the same name can be defined more than once.
One definition can be marked `[linux]` and another `[macos]`. With
`set allow-duplicate-recipes`, the root can override a recipe from an import,
and two imports can both define `build`. Without the setting those two are
errors, in `just` and in the `duplicate-recipe` rule.

Hover, go to definition, and every rule have to agree on which definition is in
effect, and it has to be the one `just` would run.

A `ModuleView` is the analysis's view of one module, where the root justfile
counts as a module too. It holds the module's file, the files it pulls in
through imports, and a table of the symbols they define.
[`Declarations::new`](https://github.com/terror/just-lsp/blob/master/src/declarations.rs){target="_blank"}
decides which definition goes in the table by giving each one a sort key:

```rust
keys.push((
  declaration.is_enabled(),
  Reverse(document.load_depth),
  order,
  declaration.range().start,
));
```

For each name, the definition with the largest key wins. In order of
importance, the fields are:

1. Whether the definition is enabled. On macOS, a recipe marked `[macos]`
   beats one marked `[linux]`.
2. Load depth, reversed. The root beats its imports, and a direct import beats
   a nested one.
3. Load order, for files at the same depth. `ImportScope` keeps pending imports
   on a stack, so the import written first is walked last, and the file walked
   last wins.
4. Position in the file. The later definition wins.

Each field has its own test, with names like
`equal_depth_imports_use_lifo_precedence` and
`root_overrides_imported_declarations`.

### Names

The table settles which definition a name can refer to. What an identifier
refers to also depends on where it sits, and scoping in `just` has a few cases
that are easy to get wrong. Take parameter defaults:

```just
target := "prod"

deploy target=target mode=target:
  ./deploy {{target}} {{mode}}
```

In `target=target`, the default is the global `target`, because a parameter
isn't in scope inside its own default. In `mode=target`, it's the parameter
`target`, because earlier parameters are visible to later defaults. Inside the
body, the parameter `target` shadows the global.

Working out what each identifier refers to is called binding.
[`Bindings`](https://github.com/terror/just-lsp/blob/master/src/bindings.rs){target="_blank"}
ties identifiers in a document to a recipe, variable, parameter, function, or
builtin, or marks them unresolved. It gets parameter defaults right by resolving
each default against the parameters seen so far, and only then adding the
current one:

```rust
let mut locals = Vec::new();

// ...

for node in parameters_node.find_all("^parameter, ^variadic_parameter") {
  let Some(parameter_node) = Parameter::unwrap_variadic(&node) else {
    continue;
  };

  if let Some(default_node) = parameter_node.child_by_field_name("default") {
    for identifier in document.get_expression_identifiers(&default_node) {
      self.expression(view, document, globals, identifier, &locals);
    }
  }

  // ...

  locals.push((name, binding));
}
```

Attribute arguments have scopes too. Some can see every parameter and some only
globals, while the `value` of an `[arg(...)]` sees just the parameters before
the one it describes. Each attribute's entry in
[`BUILTINS`](https://github.com/terror/just-lsp/blob/master/src/builtins.rs){target="_blank"},
a hand-written table of 173 attributes, functions, constants, and settings,
records the scope of each argument.

An identifier that doesn't resolve becomes a diagnostic, and so does a
dependency on a recipe that doesn't exist. If a known name is within edit
distance two, the diagnostic suggests it and offers a quick fix. For `buld`, the
suggestion is `build`:

```rust
fn find_suggestion<'a>(
  &self,
  candidates: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
  candidates
    .into_iter()
    .map(|candidate| (strsim::levenshtein(self, candidate), candidate))
    .filter(|(distance, _)| *distance < 3)
    .min_by(|(left_distance, left), (right_distance, right)| {
      left_distance
        .cmp(right_distance)
        .then_with(|| left.cmp(right))
    })
    .map(|(_, candidate)| candidate.to_owned())
}
```

Ties go to the candidate that sorts first, so the same typo always gets the
same suggestion.

### Rules

The last stage is the `Analyzer`. It runs 61 rules, one per file in
[`src/rule/`](https://github.com/terror/just-lsp/tree/master/src/rule){target="_blank"}.
They catch undefined names, dependency cycles, duplicate definitions, unused
variables and parameters, misplaced attributes, settings with the wrong type,
deprecated functions, and unstable features used without `set unstable`.

Each rule is declared with a macro. This is the one that catches `buld`:

```rust
define_rule! {
  UnresolvedDependencyRule {
    id: "unresolved-dependency",
    title: "missing dependency",
    severity: Error,
  }
}

impl UnresolvedDependencyRule {
  fn run(context: &RuleContext<'_>) -> Vec<Diagnostic> {
    context
      .recipes(Scope::Local)
      .flat_map(|recipe| &recipe.dependencies)
      .filter_map(|dependency| {
        let path = &dependency.name;

        Some(match context.unresolved_recipe(path)? {
          UnresolvedRecipe::Module(segment) => Diagnostic::new(
            format!("Module `{}` not found", segment.value),
            segment.range,
          ),
          UnresolvedRecipe::Recipe { suggestion: None } => Diagnostic::new(
            format!("Recipe `{path}` not found"),
            dependency.range,
          ),
          UnresolvedRecipe::Recipe {
            suggestion: Some(suggestion),
          } => Diagnostic::new(
            format!("Recipe `{path}` not found. Did you mean `{suggestion}`?"),
            dependency.range,
          )
          .quickfix(Quickfix::replacement(
            path.name(),
            suggestion.name().value.clone(),
          )),
        })
      })
      .collect()
  }
}
```

The macro generates the `Rule` impl and registers the rule with
[`inventory`](https://github.com/dtolnay/inventory){target="_blank"}:

```rust
inventory::submit!(&$name as &dyn Rule);
```

`inventory` collects the registrations at startup, before `main` runs. There's
no table of rules to keep in sync, so adding a rule means adding a file and its
`mod` line. The analyzer runs whatever was registered:

```rust
let context = RuleContext::new(&self.view);

let default = Config::default();

let config = self.config.unwrap_or(&default);

let mut diagnostics = inventory::iter::<&dyn Rule>
  .into_iter()
  .flat_map(|rule| {
    let Some(severity) =
      config.rule_config(rule.id()).severity(rule.severity())
    else {
      return Vec::new();
    };

    rule
      .run(&context)
      .into_iter()
      .map(|diagnostic| Diagnostic {
        id: rule.id(),
        display: rule.title(),
        severity,
        ..diagnostic
      })
      .collect()
  })
  .collect::<Vec<_>>();
```

Several rules need the same facts: bindings, attributes, function calls, which
definitions are used. `RuleContext` gathers these once per analysis pass and
shares them.

You can change a rule's severity, or turn it off, in your editor settings or in
a `just-lsp.toml` beside the root justfile or in a directory above it:

```toml
[rules]
unused-recipe-parameter = "off"
unresolved-dependency = "warning"
```

The rules have documentation pages that state their default severity. A test
reads those pages and fails if one disagrees with the code.

### Cycles

Circular imports were found by the loader, back in [Projects](#projects), so
their rule only has to report them. Cycles between recipes have to be searched
for:

```just
foo: bar
bar: baz
baz: bar
```

The simplest check, flagging every recipe that can reach a cycle, would also
report `foo`, which only depends on the cycle. The diagnostics should go on
`bar` and `baz`, since those are the recipes you'd have to edit.

```{=html}
<figure class="jl-figure">
<svg class="jl-diagram" viewBox="0 0 650 200" role="img" aria-label="Only recipes inside a strongly connected component are reported" xmlns="http://www.w3.org/2000/svg">
  <defs><marker id="jl-m4" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" class="jl-head"/></marker></defs>
  <rect x="225" y="34" width="410" height="150" rx="14" class="jl-frame jl-accent jl-dashed"/>
  <text x="430" y="24" text-anchor="middle" class="jl-note">strongly connected component</text>
  <rect x="20" y="66" width="120" height="44" rx="8" class="jl-box"/><text x="80" y="93" text-anchor="middle" class="jl-name">foo</text>
  <rect x="255" y="66" width="120" height="44" rx="8" class="jl-box"/><text x="315" y="93" text-anchor="middle" class="jl-name">bar</text>
  <rect x="485" y="66" width="120" height="44" rx="8" class="jl-box"/><text x="545" y="93" text-anchor="middle" class="jl-name">baz</text>
  <line x1="140" y1="88" x2="253" y2="88" class="jl-line" marker-end="url(#jl-m4)"/>
  <text x="181" y="80" text-anchor="middle" class="jl-note">depends on</text>
  <path d="M375 78 C410 52 450 52 483 78" class="jl-line" marker-end="url(#jl-m4)"/>
  <path d="M485 98 C450 124 410 124 377 98" class="jl-line" marker-end="url(#jl-m4)"/>
  <text x="80" y="134" text-anchor="middle" class="jl-note">not reported</text>
  <text x="315" y="148" text-anchor="middle" class="jl-mono jl-hot">bar → baz → bar</text>
  <text x="545" y="148" text-anchor="middle" class="jl-mono jl-hot">baz → bar → baz</text>
  <text x="315" y="168" text-anchor="middle" class="jl-note">reported</text>
  <text x="545" y="168" text-anchor="middle" class="jl-note">reported</text>
</svg>
<figcaption><code>foo</code> depends on a cycle but is not part of one, so only <code>bar</code> and <code>baz</code> are reported.</figcaption>
</figure>
```

[`Graph`](https://github.com/terror/just-lsp/blob/master/src/graph.rs){target="_blank"}
finds [strongly connected
components](https://en.wikipedia.org/wiki/Strongly_connected_component){target="_blank"}
with Kosaraju's algorithm, written iteratively so that a long dependency chain
can't overflow the stack.

A recipe is reported only if one of its own dependencies is in the same
component. A breadth-first search from the first such dependency finds the
shortest path back to the recipe, and that path goes in the message:

```
Recipe `bar` has circular dependency `bar -> baz -> bar`
```

Cycles between variables, as in `a := b` and `b := a`, are found with the same
`Graph` type.

### One file, many projects

So far each file has been analyzed as part of one project. A file can belong to
more than one. Suppose `shared.just` is imported by two roots, `./justfile` and
`./api/justfile`. The two projects can have different variables in scope, and a
reference in `shared.just` may resolve in one and fail in the other.

The workspace analyzes the file once for every project and module that loads it
and combines the results with
[`Diagnostic::merge`](https://github.com/terror/just-lsp/blob/master/src/diagnostic.rs){target="_blank"}.
It keeps the diagnostics from every pass, minus duplicates, and keeps a quick
fix only if every pass proposes it.

```{=html}
<figure class="jl-figure">
<svg class="jl-diagram" viewBox="0 0 650 220" role="img" aria-label="Merging the diagnostics of a file shared by two projects" xmlns="http://www.w3.org/2000/svg">
  <defs><marker id="jl-m5" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" class="jl-head"/></marker></defs>
  <rect x="5" y="10" width="190" height="86" rx="8" class="jl-box"/><text x="100" y="36" text-anchor="middle" class="jl-name">in ./justfile</text><text x="100" y="60" text-anchor="middle" class="jl-mono">version not found</text><text x="100" y="80" text-anchor="middle" class="jl-note">fix: rename to versions</text>
  <rect x="5" y="124" width="190" height="86" rx="8" class="jl-box"/><text x="100" y="150" text-anchor="middle" class="jl-name">in ./api/justfile</text><text x="100" y="174" text-anchor="middle" class="jl-mono">no diagnostics</text><text x="100" y="194" text-anchor="middle" class="jl-note">version is defined here</text>
  <rect x="245" y="67" width="160" height="86" rx="8" class="jl-box"/><text x="325" y="93" text-anchor="middle" class="jl-mono">Diagnostic::merge</text><text x="325" y="117" text-anchor="middle" class="jl-note">diagnostics: union</text><text x="325" y="135" text-anchor="middle" class="jl-note">fixes: intersection</text>
  <line x1="195" y1="53" x2="243" y2="92" class="jl-line" marker-end="url(#jl-m5)"/>
  <line x1="195" y1="167" x2="243" y2="128" class="jl-line" marker-end="url(#jl-m5)"/>
  <line x1="405" y1="110" x2="453" y2="110" class="jl-line" marker-end="url(#jl-m5)"/>
  <rect x="455" y="67" width="190" height="86" rx="8" class="jl-box jl-accent"/><text x="550" y="93" text-anchor="middle" class="jl-name">shown in shared.just</text><text x="550" y="117" text-anchor="middle" class="jl-mono">version not found</text><text x="550" y="137" text-anchor="middle" class="jl-note">no quick fix</text>
</svg>
<figcaption>Diagnostics are unioned and quick fixes are intersected.</figcaption>
</figure>
```

Here, renaming `version` to `versions` would fix `./justfile` and break
`./api/justfile`, so the diagnostic appears without a fix.

That's the end of the pipeline. The merged diagnostics go back to
`publish_diagnostics`, which sends the editor a `publishDiagnostics` for the
edited file, and `buld` gets its underline.

### Everything else

The other features are requests. They take the read lock and mostly answer from
the documents and projects the last edit left behind.

For builtins, hover and completion read from the `BUILTINS` table. Each entry
has Markdown documentation, and attributes and functions have a signature.
Attribute entries also record where the attribute is allowed, and the rules read
the same data.

Go to definition, find references, and rename go through
[`Resolver`](https://github.com/terror/just-lsp/blob/master/src/resolver.rs){target="_blank"},
which maps an identifier to a `Symbol` and then to every place that symbol
appears, in any file of the project.

Semantic tokens come from `tree-sitter-highlight`. It runs the grammar's
`highlights.scm` queries, the kind editors use for tree-sitter highlighting, and
maps the results onto LSP token types. You get that highlighting whether or not
your editor ships a tree-sitter grammar for `just`.

`just` already has a formatter, and I didn't want a second one that could
disagree with it. So formatting writes the buffer to a temporary file next to
the original and runs `just --fmt` on it. The cost is that formatting only works
if `just` is on your `PATH`.

Code lenses put a Run button above each recipe. Clicking it runs
`just --justfile <path> <recipe>` and streams the output into a buffer in the
editor. Recipes with required arguments can't be run this way yet.

Other requests include document links, document symbols, folding ranges,
selection ranges, and workspace symbols.

### Outside the editor

The analysis doesn't depend on an editor. It's also available as a subcommand
and as a WebAssembly module.

`just-lsp analyze` runs the rules on a justfile and prints the results with
[ariadne](https://github.com/zesterer/ariadne){target="_blank"}:

```
warning[unused-variable]: unused variable
   ╭─[ justfile:1:1 ]
   │
 1 │ version := "1.0"
   │ ───┬───
   │    ╰───── Variable `version` appears unused
───╯
error[unresolved-dependency]: missing dependency
   ╭─[ justfile:3:8 ]
   │
 3 │ build: compile
   │        ───┬───
   │           ╰───── Recipe `compile` not found
───╯
error[unresolved-dependency]: missing dependency
   ╭─[ justfile:6:7 ]
   │
 6 │ test: buld
   │       ──┬─
   │         ╰─── Recipe `buld` not found. Did you mean `build`?
───╯
error[undefined-identifier]: undefined identifier
    ╭─[ justfile:10:25 ]
    │
 10 │   ./deploy {{target}} {{verison}}
    │                         ───┬───
    │                            ╰───── Variable `verison` not found. Did you mean `version`?
────╯
```

The third diagnostic is the `buld` from the start of this post. The command
exits with a non-zero status if there are errors, so it can run in CI.

[`just-lsp-wasm`](https://github.com/terror/just-lsp/tree/master/crates/just-lsp-wasm){target="_blank"} wraps `Analyzer`
and `Resolver` with `wasm-bindgen`, and
[typeshare](https://github.com/1Password/typeshare){target="_blank"} generates matching
TypeScript types. The
[playground](https://www.just-lsp.systems/playground){target="_blank"} on the website uses
it to show diagnostics, hovers, and quick fixes in the browser, without a
server.

### Testing

Most of the bugs I've fixed came from two parts interacting: an emoji inside an
edit, an imported file open with unsaved changes, a diamond import, a parameter
default that refers to an earlier parameter. Tests at a single level wouldn't
catch those.

The lowest level covers the primitives: Unicode conversions, rope edits, range
math, and the selector language. Above that, rules are tested with an
`AnalyzerTest` builder that takes a justfile, any other files it needs, and the
exact diagnostics expected. This one is from `unresolved-dependency`:

```rust
AnalyzerTest::new(indoc! {
  "
  foo:
    echo \"foo\"

  bar: baz
    echo \"bar\"
  "
})
.error(
  "Recipe `baz` not found. Did you mean `bar`?",
  lsp::Range::at(3, 5, 3, 8),
)
.run();
```

Protocol tests use a `Test` builder that drives a real server through
`tower-test`. Each one sends a sequence of opens, changes, closes, saves, and
file-watch events, and checks every response.

In this one, a justfile imports `foo.just`, which imports `bar.just`. Opening
`foo.just` with an empty buffer makes `bar` unresolvable, so a hover on `bar`
returns nothing. Closing `foo.just` without saving restores the version on disk,
and the hover works again:

```rust
Test::new()
  .file("foo.just", "import 'bar.just'")
  .file("bar.just", "bar:")
  .initialize()
  .open("justfile", "import 'foo.just'\n\nfoo: bar")
  .open("foo.just", "")
  .hover("justfile", lsp::Position::new(2, 5), None)
  .close("foo.just")
  .hover(
    "justfile",
    lsp::Position::new(2, 5),
    Some(lsp::Hover {
      contents: lsp::HoverContents::Markup(lsp::MarkupContent {
        kind: lsp::MarkupKind::PlainText,
        value: "bar:".into(),
      }),
      range: Some(lsp::Range::at(2, 5, 2, 8)),
    }),
  )
  .run()
  .await
```

Integration tests run the compiled binary against temporary directories, and the
examples in doc comments on public functions run as tests too.

There are also two `cargo fuzz` targets. One feeds arbitrary bytes to the parser
and the other feeds arbitrary strings to the analyzer. Inputs that crashed or
hung are kept in `fuzz/regressions`. A separate unit test nests an expression a
thousand parentheses deep, to check that nothing overflows the stack.

### What's next

The single lock and the whole-project rebuilds have held up for justfiles of
ordinary size. They do worse in large multi-file projects. In one from the
GitHub sample, 17,600 lines in 48 files, an edit to a 74-line module takes 171
ms.

I plan on caching each file's analysis, so that an edit only redoes the file it
touched and the files that depend on it. I'd also like to cancel requests that
a newer edit has made stale.

To try it:

```sh
cargo install just-lsp
```

The [documentation](https://www.just-lsp.systems/documentation){target="_blank"}
covers setup for Neovim, VS Code, and Zed. 