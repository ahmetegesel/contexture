# AST and Documentation Graph Specification

## 1. Overview and Architecture

The `ast-doc-graph` extension bridges code structure and architectural documentation. It connects code symbols, syntactic call graphs, and documentation rules into a unified SQLite database with Full-Text Search (FTS5) and recursive Common Table Expressions (CTEs).

### 1.1 Invariants
* Zero dependency in Contexture core: extension files live strictly under the extension root, `extensions/ast-doc-graph/.contexture/extensions/modules/ast-doc-graph/` in the extension and `.contexture/extensions/modules/ast-doc-graph/` once installed. No dependencies or node modules are installed in Contexture root.
* Decoupled pipeline: Extractors emit intermediate line-delimited JSON (JSONL). The ingestion loader consumes standard JSONL streams regardless of source programming language.
* Instant retrieval: Retrieval queries execute directly against `/usr/bin/sqlite3` with zero runtime startup overhead.
* Cycle safety: Recursive call graph traversals enforce depth boundaries and path tracking to guarantee termination across mutually recursive calls.

### 1.2 Pipeline Components
1. AST Extractor: Parses repository source files (TypeScript, Python, Go, Rust, etc.) into `symbols.jsonl` and `edges.jsonl`.
2. Docs Extractor: Parses documentation files into `docs.jsonl`, `doc_rules.jsonl`, and `doc_pitfalls.jsonl`.
3. Ingestion Loader: Populates SQLite relational tables, compiles FTS5 indexes, and resolves `GOVERNS`, `WARNS`, and `COVERS` edges.
4. Query CLI: Executes symbol searches, call graph traversals, and governance lookups via SQLite.

```
+---------------------+     +----------------------+
| Source Code (.ts)   |     | Documentation (.md)  |
+---------------------+     +----------------------+
           |                            |
           v                            v
   [AST Extractor]              [Docs Extractor]
           |                            |
           +-------------+--------------+
                         |
                         v
              Intermediate JSONL Files
            * symbols.jsonl   * docs.jsonl
            * edges.jsonl     * doc_rules.jsonl
                              * doc_pitfalls.jsonl
                         |
                         v
                [Ingestion Loader]
                         |
                         v
              SQLite Database (.db)
            * Relational tables (symbols, edges, docs, rules, pitfalls)
            * Virtual tables (fts_symbols trigram, fts_docs unicode61)
            * Inferred edges (GOVERNS, WARNS, COVERS)
                         |
                         v
              [CLI Retrieval Tool]
```

---

## 2. Intermediate JSONL Data Contracts

Each line of an intermediate JSONL file represents a single valid JSON object. All string values are UTF-8 encoded.

### 2.1 `symbols.jsonl`
Captures code symbols declared in the codebase.

* `id` (string, required): Unique identifier for the symbol (format: `sym:<file_path>:<qname>` or UUID).
* `name` (string, required): Bare identifier name (example: `startSession`).
* `qname` (string, required): Qualified identifier name including namespace or enclosing object/class (example: `CascadeCore.startSession`).
* `kind` (string, required): Symbol kind (`function`, `method`, `class`, `interface`, `variable`, `constant`, `type_alias`).
* `file` (string, required): Relative file path from repository root (example: `backend/core/cascadeCore.ts`).
* `line_start` (integer, required): 1-indexed start line number.
* `line_end` (integer, required): 1-indexed end line number.
* `signature` (string, optional/nullable): Parameter and return type signature (example: `(config: SessionConfig) => SessionResult`).
* `docstring` (string, optional/nullable): Extracted JSDoc or docstring comment.

Sample line:
```json
{"id":"sym:backend/core/cascadeCore.ts:CascadeCore.startSession","name":"startSession","qname":"CascadeCore.startSession","kind":"method","file":"backend/core/cascadeCore.ts","line_start":35,"line_end":78,"signature":"(config: SessionConfig) => SessionResult","docstring":"Initializes cascade session state and validates participant status."}
```

### 2.2 `edges.jsonl`
Captures structural relationships between entities.

* `source` (string, required): Identifier or qname of the source entity.
* `target` (string, required): Identifier or qname of the target entity.
* `kind` (string, required): Relationship type (`CALLS`, `DEFINES`, `REFERENCES`, `IMPORTS`).

Sample line:
```json
{"source":"sym:backend/services/sessionService.ts:SessionService.startSession","target":"sym:backend/core/cascadeCore.ts:CascadeCore.startSession","kind":"CALLS"}
```

### 2.3 `docs.jsonl`
Captures documentation unit metadata.

* `id` (string, required): Unique identifier for the documentation unit (format: `doc:<path_slug>`, the markdown path relative to the repository root with the docs walk folder (`--docs-root`) and the `.md` suffix stripped and each `/` read as `:`, so a corpus doc at `<docs root>/<repo>/<slug>.md` is `doc:<repo>:<slug>` at the drawer root and at `docs` alike; a path with no folder left takes its header's `doc:<repo>:<slug>`).
* `repo` (string, required): Repository or module identifier (example: `bilingo-mvp`).
* `kind` (string, required): Document kind (`protocol`, `guide`, `reference`, `architecture`).
* `summary` (string, required): One-line summary describing the document purpose.
* `sources` (array of strings, required): Glob patterns or relative paths of source files governed by this document.
* `keywords` (array of strings, required): Topics and conceptual keywords.
* `file` (string, optional): The project-relative path of the markdown file holding the unit; the loader records the unit under it as a `DEFINES` edge from that file.

Sample line:
```json
{"id":"doc:toisto:cascade-protocol","repo":"bilingo-mvp","kind":"protocol","summary":"Cascade protocol execution lifecycle and state transitions","sources":["backend/core/cascadeCore.ts","backend/services/sessionService.ts"],"keywords":["cascade","session","lifecycle","transitions"]}
```

### 2.4 `doc_rules.jsonl`
Captures normative contract rules declared within documentation units.

* `id` (string, required): Unique identifier for the rule (format: `rule:<doc_slug>:<rule_slug>`).
* `doc_id` (string, required): Foreign reference to `docs.id`.
* `statement` (string, required): Normative rule statement.
* `evidence_symbols` (array of strings, required): Array of code identifiers or qnames extracted from evidence declaration.
* `evidence_raw` (string, optional/nullable): Raw evidence string from documentation markdown.
* `detail` (string, optional/nullable): Detailed explanation of rule enforcement and rationale.
* `anti` (string, optional/nullable): Anti-pattern description (what to avoid).
* `good` (string, optional/nullable): Recommended pattern description (what to do).

Sample line:
```json
{"id":"rule:cascade-protocol:peek-tracking","doc_id":"doc:toisto:cascade-protocol","statement":"Record peek counts on learner interaction lines","evidence_symbols":["recordPeek","setTotalUserLines","isUserLine","LEARNER_SPEAKERS"],"evidence_raw":"recordPeek; setTotalUserLines; isUserLine; LEARNER_SPEAKERS","detail":"Learner interaction lines must persist peek counts across session restarts to ensure accurate spaced repetition intervals.","anti":"Incrementing peek count without checking learner line ownership.","good":"Invoking recordPeek exclusively when isUserLine returns true."}
```

### 2.5 `doc_pitfalls.jsonl`
Captures documented gotchas, anti-patterns, and hazards.

* `id` (string, required): Unique identifier for the pitfall (format: `pitfall:<doc_slug>:<pitfall_slug>`).
* `doc_id` (string, required): Foreign reference to `docs.id`.
* `severity` (string, required): Severity level (`critical`, `high`, `medium`, `low`).
* `type` (string, required): Pitfall categorization (`gotcha`, `anti-pattern`, `edge-case`, `performance`).
* `statement` (string, required): Description of the pitfall.
* `trigger` (string, optional/nullable): Conditions that trigger the hazard.
* `evidence_symbols` (array of strings, required): Array of code identifiers or qnames linked to the pitfall.
* `evidence_raw` (string, optional/nullable): Raw evidence string from documentation markdown.

Sample line:
```json
{"id":"pitfall:cascade-protocol:levenshtein-threshold","doc_id":"doc:toisto:cascade-protocol","severity":"high","type":"gotcha","statement":"Levenshtein distance calculation diverges on unnormalized unicode strings","trigger":"Input strings containing combining diacritics or non-breaking spaces","evidence_symbols":["calculateLevenshtein","normalizeText"],"evidence_raw":"calculateLevenshtein; normalizeText"}
```

---

## 3. SQLite DDL and Schema Definition

The SQLite database uses normalized relational tables, secondary lookup indexes, and FTS5 virtual tables.

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;

/* ========================================================================= */
/* 1. Relational Tables                                                      */
/* ========================================================================= */

CREATE TABLE IF NOT EXISTS symbols (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    qname TEXT NOT NULL,
    kind TEXT NOT NULL,
    file TEXT NOT NULL,
    line_start INTEGER NOT NULL,
    line_end INTEGER NOT NULL,
    signature TEXT,
    docstring TEXT
);

CREATE INDEX IF NOT EXISTS idx_symbols_name ON symbols(name);
CREATE INDEX IF NOT EXISTS idx_symbols_qname ON symbols(qname);
CREATE INDEX IF NOT EXISTS idx_symbols_file ON symbols(file);
CREATE INDEX IF NOT EXISTS idx_symbols_kind ON symbols(kind);

CREATE TABLE IF NOT EXISTS edges (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    target TEXT NOT NULL,
    kind TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_edges_source ON edges(source);
CREATE INDEX IF NOT EXISTS idx_edges_target ON edges(target);
CREATE INDEX IF NOT EXISTS idx_edges_kind ON edges(kind);
CREATE INDEX IF NOT EXISTS idx_edges_source_kind ON edges(source, kind);
CREATE INDEX IF NOT EXISTS idx_edges_target_kind ON edges(target, kind);

CREATE TABLE IF NOT EXISTS docs (
    id TEXT PRIMARY KEY,
    repo TEXT NOT NULL,
    kind TEXT NOT NULL,
    summary TEXT NOT NULL,
    sources TEXT NOT NULL,
    keywords TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_docs_repo ON docs(repo);
CREATE INDEX IF NOT EXISTS idx_docs_kind ON docs(kind);

CREATE TABLE IF NOT EXISTS rules (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
    statement TEXT NOT NULL,
    evidence_symbols TEXT NOT NULL,
    evidence_raw TEXT,
    detail TEXT,
    anti TEXT,
    good TEXT
);

CREATE INDEX IF NOT EXISTS idx_rules_doc_id ON rules(doc_id);

CREATE TABLE IF NOT EXISTS pitfalls (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
    severity TEXT NOT NULL,
    type TEXT NOT NULL,
    statement TEXT NOT NULL,
    trigger TEXT,
    evidence_symbols TEXT NOT NULL,
    evidence_raw TEXT
);

CREATE INDEX IF NOT EXISTS idx_pitfalls_doc_id ON pitfalls(doc_id);
CREATE INDEX IF NOT EXISTS idx_pitfalls_severity ON pitfalls(severity);

CREATE TABLE IF NOT EXISTS indexed_files (
    file TEXT PRIMARY KEY,
    mtime REAL NOT NULL,
    hash TEXT NOT NULL,
    indexed_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_indexed_files_mtime ON indexed_files(mtime);

/* One row: the absolute repository and source scan roots of the last full index, its docs walk folder relative to the repository root or the logical address prefix, and how its docs side was read */
CREATE TABLE IF NOT EXISTS graph_meta (
    repo_root TEXT NOT NULL,
    src_root TEXT NOT NULL,
    docs_root TEXT,
    docs_mode TEXT
);

/* ========================================================================= */
/* 2. Full-Text Search (FTS5) Virtual Tables                                 */
/* ========================================================================= */

/* Trigram tokenization enables code substring matching and CamelCase lookup */
CREATE VIRTUAL TABLE IF NOT EXISTS fts_symbols USING fts5(
    symbol_id UNINDEXED,
    name,
    qname,
    file,
    docstring,
    tokenize = 'trigram'
);

/* Unicode61 tokenization enables standard BM25 ranking for prose docs       */
CREATE VIRTUAL TABLE IF NOT EXISTS fts_docs USING fts5(
    doc_id UNINDEXED,
    entity_id UNINDEXED,
    entity_type UNINDEXED,
    title,
    content,
    keywords,
    tokenize = 'unicode61'
);

/* ========================================================================= */
/* 3. Automatic Synchronization Triggers for FTS5                            */
/* ========================================================================= */

CREATE TRIGGER IF NOT EXISTS trg_symbols_ai AFTER INSERT ON symbols BEGIN
    INSERT INTO fts_symbols(symbol_id, name, qname, file, docstring)
    VALUES (new.id, new.name, new.qname, new.file, coalesce(new.docstring, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_symbols_ad AFTER DELETE ON symbols BEGIN
    DELETE FROM fts_symbols WHERE symbol_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_symbols_au AFTER UPDATE ON symbols BEGIN
    DELETE FROM fts_symbols WHERE symbol_id = old.id;
    INSERT INTO fts_symbols(symbol_id, name, qname, file, docstring)
    VALUES (new.id, new.name, new.qname, new.file, coalesce(new.docstring, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_docs_ai AFTER INSERT ON docs BEGIN
    INSERT INTO fts_docs(doc_id, entity_id, entity_type, title, content, keywords)
    VALUES (new.id, new.id, 'doc', new.id, new.summary, new.keywords);
END;

CREATE TRIGGER IF NOT EXISTS trg_docs_ad AFTER DELETE ON docs BEGIN
    DELETE FROM fts_docs WHERE doc_id = old.id AND entity_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_rules_ai AFTER INSERT ON rules BEGIN
    INSERT INTO fts_docs(doc_id, entity_id, entity_type, title, content, keywords)
    VALUES (new.doc_id, new.id, 'rule', new.statement, coalesce(new.detail, ''), coalesce(new.evidence_raw, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_rules_ad AFTER DELETE ON rules BEGIN
    DELETE FROM fts_docs WHERE entity_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_pitfalls_ai AFTER INSERT ON pitfalls BEGIN
    INSERT INTO fts_docs(doc_id, entity_id, entity_type, title, content, keywords)
    VALUES (new.doc_id, new.id, 'pitfall', new.statement, coalesce(new.trigger, ''), coalesce(new.evidence_raw, ''));
END;

CREATE TRIGGER IF NOT EXISTS trg_pitfalls_ad AFTER DELETE ON pitfalls BEGIN
    DELETE FROM fts_docs WHERE entity_id = old.id;
END;

/* ========================================================================= */
/* 4. Cascading Edge Deletion Triggers                                      */
/* ========================================================================= */

CREATE TRIGGER IF NOT EXISTS trg_symbols_del_edges AFTER DELETE ON symbols BEGIN
    DELETE FROM edges WHERE source = old.id OR target = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_docs_del_edges AFTER DELETE ON docs BEGIN
    DELETE FROM edges WHERE source = old.id OR target = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_rules_del_edges AFTER DELETE ON rules BEGIN
    DELETE FROM edges WHERE source = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_pitfalls_del_edges AFTER DELETE ON pitfalls BEGIN
    DELETE FROM edges WHERE source = old.id;
END;
```

### 3.1 File Tracking Schema (indexed_files)
The `indexed_files` table tracks modification times and cryptographic hashes of indexed source and documentation files, one row for every file the last full index discovered and every file a delta added since (Section 7.1):
* `file` (string, primary key): Repository-relative file path (example: `backend/core/cascadeCore.ts`), or a documentation unit's logical address `docs/<repo>/<slug>.md` when the docs side was read through the docs module.
* `mtime` (real, required): File modification timestamp in seconds since unix epoch with fractional second precision; 0 for a logical doc address, whose freshness is its hash.
* `hash` (string, required): SHA-256 hexadecimal content hash for content drift verification; for a logical doc address the read verb's own sha256 of the stored bytes.
* `indexed_at` (datetime, required): Timestamp when the file was processed into the database.

### 3.2 Recorded Roots (graph_meta)
The `graph_meta` table holds one row, written by every full load in its transaction and never by a delta, so the graph knows the repository it indexed whatever folder its database sits in or a query runs from:
* `repo_root` (string, required): The absolute repository root of the last full index (`--repo-root`, the working folder by default).
* `src_root` (string, required): The absolute source scan root of that index (`--src-dir` resolved against the repository root, else the repository root).
* `docs_root` (string, nullable): The docs side's folder relative to the repository root (`--docs-root`): `docs` in both modes, the logical address prefix in the read mode and the walk folder in the walk mode. A load over a `graph_meta` made before the column adds it (`ALTER TABLE`, empty until the next full load), since the schema's `CREATE TABLE IF NOT EXISTS` never adds a column.
* `docs_mode` (string, nullable): How the docs side was read: `read` through the docs module's read verb under its installed name, `walk` over the repository's markdown, null in a graph made before the column until its next full load. A delta from a read-mode graph compares the read verb's hash form with `indexed_files`; the query does so only under ctx dispatch.

Every delta checks its roots against the row (Section 7.1) and the query scans them (Section 8.1). A graph loaded by an earlier release holds no row (a delta's schema application adds the empty table) until its next full index.

### 3.3 Cascading Edge Deletion Triggers
When files are updated incrementally, old symbols, docs, rules, and pitfalls are purged. Because SQLite foreign key constraints only apply to parent-child table relationships (`rules.doc_id` and `pitfalls.doc_id` referencing `docs.id`), graph edges (`edges` table) store arbitrary polymorphic entity identifiers. To guarantee zero orphan edges during delta updates:
* `trg_symbols_del_edges`: Purges edges where `source` or `target` matches deleted symbol id.
* `trg_docs_del_edges`: Purges edges where `source` or `target` matches deleted doc id.
* `trg_rules_del_edges`: Purges edges where `source` matches deleted rule id.
* `trg_pitfalls_del_edges`: Purges edges where `source` matches deleted pitfall id.

---

## 4. Cycle-Safe Recursive CTE Graph Queries

Graph call hierarchies may contain cycles resulting from recursion or mutual invocations. Without cycle protection, recursive CTEs enter infinite loops.

Protection mechanism:
1. Path accumulation: Maintain a string path recording all visited identifiers delimited by slashes (format: `'/node1/node2/'`).
2. Cycle check: Before expanding the next node, evaluate `INSTR(path, '/' || next_node || '/') == 0`. If `INSTR` returns a positive index, the node was previously visited and the recursive branch terminates.
3. Depth bound: Constrain traversal depth with `depth < :max_depth` (default: 5).

### 4.1 Upstream Callers Query
Discovers all callers that directly or indirectly invoke a designated target symbol.

```sql
/* Find callers invoking target symbol :target_id up to max_depth */
WITH RECURSIVE upstream_callers(id, depth, path) AS (
    /* Base case: target node */
    SELECT
        :target_id AS id,
        0 AS depth,
        '/' || :target_id || '/' AS path
    UNION ALL
    /* Recursive step: join edges where target is current node, next node is e.source */
    SELECT
        e.source AS id,
        uc.depth + 1 AS depth,
        uc.path || e.source || '/' AS path
    FROM upstream_callers uc
    JOIN edges e ON uc.id = e.target AND e.kind = 'CALLS'
    WHERE uc.depth < :max_depth
      AND INSTR(uc.path, '/' || e.source || '/') == 0
)
SELECT
    uc.depth,
    uc.id AS symbol_id,
    s.name,
    s.qname,
    s.kind,
    s.file,
    s.line_start,
    s.line_end,
    uc.path
FROM upstream_callers uc
LEFT JOIN symbols s ON uc.id = s.id OR uc.id = s.qname
WHERE uc.depth > 0
ORDER BY uc.depth ASC, uc.id ASC;
```

When path tracking is formulated from the perspective of the traversed edge:
* Upstream callers: `INSTR(cg.path, '/' || e.source || '/') == 0` guarantees the source caller being added has not already been visited. When path records target steps, checking `INSTR(cg.path, e.target) == 0` ensures edge target invariants. Both forms enforce cycle immunity.

### 4.2 Downstream Callees Query
Discovers all functions and methods directly or indirectly called by a designated root symbol.

```sql
/* Find callees invoked by root symbol :source_id up to max_depth */
WITH RECURSIVE downstream_callees(id, depth, path) AS (
    /* Base case: root node */
    SELECT
        :source_id AS id,
        0 AS depth,
        '/' || :source_id || '/' AS path
    UNION ALL
    /* Recursive step: join edges where source is current node, next node is e.target */
    SELECT
        e.target AS id,
        dc.depth + 1 AS depth,
        dc.path || e.target || '/' AS path
    FROM downstream_callees dc
    JOIN edges e ON dc.id = e.source AND e.kind = 'CALLS'
    WHERE dc.depth < :max_depth
      AND INSTR(dc.path, '/' || e.target || '/') == 0
)
SELECT
    dc.depth,
    dc.id AS symbol_id,
    s.name,
    s.qname,
    s.kind,
    s.file,
    s.line_start,
    s.line_end,
    dc.path
FROM downstream_callees dc
LEFT JOIN symbols s ON dc.id = s.id OR dc.id = s.qname
WHERE dc.depth > 0
ORDER BY dc.depth ASC, dc.id ASC;
```

When path tracking evaluates visited nodes:
* Downstream callees: `INSTR(cg.path, '/' || e.target || '/') == 0` guarantees the target callee being visited has not already appeared in the path.

---

## 5. Linking Rules and Graph Edge Resolution

The ingestion loader reads intermediate JSONL files and establishes graph relationships (`edges` table).

### 5.1 GOVERNS Edge Resolution
Links contract rules (`rules` table) to the code symbols (`symbols` table) governed by those rules.

* Edge source: `rules.id`
* Edge target: `symbols.id` (or `symbols.qname`)
* Edge kind: `GOVERNS`
* Resolution algorithm:
  1. For each token in `rules.evidence_symbols`:
     a. Exact Qualified Match: Search `symbols` where `qname = :token`. If matched, link rule to `symbol.id`.
     b. Exact Bare Name Match: If no qualified match exists, search `symbols` where `name = :token`.
  2. Disambiguation via Document Scope:
     a. If multiple symbols match bare `name`, inspect the parent document (`docs` row referenced by `rules.doc_id`).
     b. Filter candidate symbols where `symbols.file` matches any pattern in `docs.sources`.
     c. If matching symbols are found within the document sources scope, link to those symbols.
     d. If no match exists within sources, or if multiple symbols remain, link to all candidates within scope to avoid dropping valid targets.

### 5.2 WARNS Edge Resolution
Links documented pitfalls and hazards (`pitfalls` table) to the code symbols subject to those pitfalls.

* Edge source: `pitfalls.id`
* Edge target: `symbols.id` (or `symbols.qname`)
* Edge kind: `WARNS`
* Resolution algorithm:
  1. For each token in `pitfalls.evidence_symbols`:
     a. Exact Qualified Match: Search `symbols` where `qname = :token`.
     b. Exact Bare Name Match: Search `symbols` where `name = :token`.
  2. Disambiguation via Document Scope:
     a. Resolve parent document `sources` globs via `pitfalls.doc_id`.
     b. Restrict candidate matches to files satisfying `docs.sources`.
  3. Create edge with `kind = 'WARNS'`.

### 5.3 COVERS Edge Resolution
Links documentation units (`docs` table) to all code files and symbols covered by the document scope.

* Edge source: `docs.id`
* Edge target: `symbols.id`
* Edge kind: `COVERS`
* Resolution algorithm:
  1. Parse the JSON array `docs.sources` for glob patterns and paths.
  2. Match all symbols where `symbols.file` satisfies any of the source globs.
  3. For every covered symbol, create edge `(source: docs.id, target: symbol.id, kind: 'COVERS')`.

---

## 6. Unified Retrieval Queries

### 6.1 Symbol Full-Text Search (Trigram)
Searches symbol identifiers and docstrings for substrings or CamelCase fragments.

```sql
SELECT
    s.id,
    s.name,
    s.qname,
    s.kind,
    s.file,
    s.line_start,
    s.line_end,
    s.signature
FROM fts_symbols fts
JOIN symbols s ON fts.symbol_id = s.id
WHERE fts_symbols MATCH :query
ORDER BY rank
LIMIT 20;
```

### 6.2 Documentation Full-Text Search (BM25)
Searches documentation titles, summaries, rules, and pitfalls using BM25 natural language ranking.

```sql
SELECT
    fts.doc_id,
    fts.entity_id,
    fts.entity_type,
    fts.title,
    snippet(fts_docs, 4, '[', ']', '...', 12) AS snippet,
    bm25(fts_docs) AS score
FROM fts_docs
WHERE fts_docs MATCH :query
ORDER BY score ASC
LIMIT 10;
```

### 6.3 Symbol Governance and Context Lookup
Given a symbol (by id or qname), retrieves all governing rules, warning pitfalls, and covering documents.

```sql
SELECT
    e.kind AS relationship,
    e.source AS source_id,
    CASE e.kind
        WHEN 'GOVERNS' THEN r.statement
        WHEN 'WARNS' THEN p.statement
        WHEN 'COVERS' THEN d.summary
    END AS description,
    p.severity,
    CASE e.kind
        WHEN 'GOVERNS' THEN r.detail
        WHEN 'WARNS' THEN p.trigger
        WHEN 'COVERS' THEN d.sources
    END AS extra_context
FROM edges e
LEFT JOIN rules r ON e.source = r.id AND e.kind = 'GOVERNS'
LEFT JOIN pitfalls p ON e.source = p.id AND e.kind = 'WARNS'
LEFT JOIN docs d ON e.source = d.id AND e.kind = 'COVERS'
WHERE e.target = :symbol_id
  AND e.kind IN ('GOVERNS', 'WARNS', 'COVERS');
```

---

## 7. Incremental Delta Indexing and Loader Mechanics

Full repository rebuilds provide a reliable clean baseline, but re-parsing every source and documentation file on every minor change introduces unnecessary latency. The delta indexing pipeline provides sub-second incremental updates for modified files.

A full load, with or without `--clean`, rebuilds the graph inside its one transaction: it deletes every row of `edges`, `fts_symbols`, `fts_docs`, `pitfalls`, `rules`, `docs`, `symbols`, `indexed_files`, and `graph_meta` (the search indexes first, so the delete triggers find them empty), writes the run's repository and source roots as the one `graph_meta` row (Section 3.2), then inserts the fresh streams. The loader keeps the last incoming row per id (what an `INSERT OR REPLACE` of them all would leave), so a name a source declares more than once (overloads, a const beside its type) adds no second search row. Each symbol and unit therefore keeps one search row across repeated runs, and a load that fails leaves the graph as it was (under `--clean`, which removes the database first, an empty graph); the sqlite3 command fallback runs the same statements with `-bail`, so it stops at its first error and the transaction rolls back.

### 7.1 Pipeline Flow in Delta Mode
A full index records every file it discovered in `indexed_files` (each TypeScript source and each docs unit at its logical address, or each markdown file of the docs walk, a source with no symbol and a markdown file with no unit included), so the table is the graph's file set and a delta can compare it with the disk and, in the read mode, with the read verb's hash form.

1. Change Detection:
   * Reconcile: every delta first lists its discovery (the TypeScript sources under the scan root and, in the walk mode, the markdown files under the docs walk, the exclusion folders applied) and asks the loader, read only (`--reconcile`), which indexed files the disk no longer has (removed) and which discovered files the graph does not hold inside a folder it already covers for their kind, that folder or one above it up to the repository root holding an indexed file of the same kind (added). In the read mode the docs side is not part of the discovered files: the delta compares the docs module's read verb's hash form (under its installed name) with the read-mode rows of `indexed_files` instead, a changed or new logical address dirty and an address the hash list no longer holds gone, and materializes the dirty docs before extraction. A file renamed or moved within the folders the graph covers therefore reads as its old path removed and its new path added whatever its modification time, while one moved, its time kept, to a folder the graph never covered leaves the graph until a full run or a delta naming it. The reconcile adds nothing outside the covered folders. Before it lists anything, the reconcile reads the recorded roots (Section 3.2): a delta whose repository root is another folder than the recorded one (compared by path, then by real path) refuses rc 1 naming both, as does one given a `--src-dir` other than the recorded source root, and the graph is left untouched; otherwise the reconcile hands back the recorded source root, which the delta's timestamp comparison scans in place of its own, so a graph built with `--src-dir` never widens, the query's inline delta included. When every indexed file is absent under the repository root, the reconcile refuses rc 1 rather than empty the graph; for a graph loaded before the record this is the only root check, so a root holding only some of its files reads the rest as removed. With `--no-reconcile` the delta keeps the reconcile's refusals and its recorded source root but removes and adds nothing, re-indexing only its named or newer files (the query's refresh of a graph without the record, Section 8.1).
   * Explicit file targets: Provided via `--file <path>` arguments or positional file arguments. A named file that is gone is removed when the graph held it, and warned and skipped otherwise; a named TypeScript file outside the recorded source root is warned and skipped.
   * Timestamp comparison: When explicit targets are omitted, `ast-doc-index --delta` also takes every discovered file newer than `graph.db` (system `find -newer`): the TypeScript sources under the recorded source root, and in the walk mode the markdown files too. Standard non-source directories (`node_modules`, `dist`, `build`, `archive`, `.git`, `.contexture`, `.worktrees`, tests) are excluded. In the read mode the docs side is compared by the read verb's hash form instead, never by file time.
   * Early exit: If no file is dirty, added, or removed, the driver exits with code 0 and leaves the database untouched.
2. Targeted Extraction:
   * Dirty and added TypeScript source files are piped directly to `extract-ts.sh` via standard input, avoiding whole-tree extraction.
   * Dirty and added Markdown documentation files, or in the read mode the materialized logical addresses, are piped directly to `extract-docs.sh`.
   * Unchanged and removed files are omitted from extractor execution, minimizing AST parser overhead.
3. Ingestion and Atomic Transaction:
   * The loader begins an exclusive database transaction.
   * Previous entities belonging to modified or removed files are removed: `DELETE FROM symbols WHERE file = ?`, every edge from or to the file, and `DELETE FROM docs WHERE id = ?` for each unit the file held: each unit the file `DEFINES` that no file the delta leaves holds too, the candidate ids of its path, and each unit whose first existing `resolveDocFile` candidate is that file, present or gone (the last two also serve a graph loaded before units carried their `DEFINES` edge).
   * Cascading triggers automatically purge corresponding edges and FTS5 index entries.
   * Fresh symbols, docs, rules, pitfalls, and syntactic edges are inserted.
4. Edge Re-linking:
   * In delta mode, incoming rules and pitfalls are re-linked against existing code symbols in the database.
   * Incoming code symbols are checked against standing contract rules and pitfalls, establishing `GOVERNS` and `WARNS` edges without requiring a full documentation re-parse.
   * `COVERS` edges are recomputed for modified source files and documents.
5. Tracking Table Update:
   * `indexed_files` records for modified and added files are upserted with fresh `mtime` and SHA-256 hash values; a logical doc address takes the read verb's sha256 and mtime 0.
   * Removed files are deleted from `indexed_files`.
   * The database file modification time is touched upon completion.

---

## 8. Zero-Daemon Just-In-Time (JIT) Freshness Lifecycle

To eliminate the operational complexity, memory footprint, and potential flakiness of persistent file watcher daemons, `ast-doc-graph` employs a lazy, zero-daemon Just-In-Time (JIT) freshness strategy inside `graph-query`.

### 8.1 Pre-Query Freshness Check
Every invocation of `graph-query` executes `check_and_sync_freshness` before evaluating the requested query:
1. Repository Root Resolution: Takes the repository and source roots the graph records (Section 3.2), never a guess, so a database kept outside its repository answers for that repository from any working folder; a recorded repository root that is absent (the repository moved) prints one notice on stderr (`[ast-doc-graph: the repository root the graph records, <root>, is absent; answering from the graph as it stands. Run a full ast-doc-index of the repository to rebuild it]`) and the query answers as the graph stands. A graph loaded before the record falls back to a guess: the database folder when it holds `.git`, `package.json`, `backend`, `docs`, a `.contexture` drawer, or `src`, else the working folder's git toplevel, else the working folder; the query then prints one notice on stderr naming the guess and the full index that records the root (`[ast-doc-graph: the graph records no repository root, so its refresh takes <root> as a guess and removes no file. Run a full ast-doc-index of the repository to record its root]`).
2. Fast Filesystem Scan: Executes system `find` comparing `.ts` and `.tsx` files under the source root against `graph.db` using `-newer`; in the walk mode the `.md` files under the repository root and the recorded docs root join it (one walk when the two roots are the same folder, the docs folder read in a query of its own), each file counted once. In the read mode the docs side is instead the docs module's read verb's hash form (under its installed name) against the read-mode rows of `indexed_files`, run only under ctx dispatch (`CTX_ROOT` set): outside it one notice names the skip and the code side still scans. The scan filters out standard build and artifact directories. On modern filesystems, this check completes in 1 to 5ms.
3. Removed Files: For a graph that records its roots, every file `indexed_files` holds that the disk no longer has counts as dirty too, so the inline delta removes it (unless every indexed file reads absent, the sign of a repository root other than the index's, when none counts); the read mode's logical doc addresses are the hash check's, not the disk's, so they are left out of it. A graph without the record counts no removed file, and its inline delta runs with `--no-reconcile` (Section 7.1), so a guess landing on another root that holds only some of the indexed paths never removes the rest; its newer files still sync, from the guessed root, until a full index records the root. This costs one existence test per indexed file on every synced query, so it grows with the graph's file count (about a tenth of a second for ten thousand files on a laptop); `--no-sync` skips it with the scan.

### 8.2 Lifecycle Threshold Bands
The query CLI applies three threshold behaviors based on the count of dirty files discovered:

| Dirty File Count | Action | Latency Profile | Description |
|---|---|---|---|
| `0` dirty files | Direct Query Execution | Sub-millisecond (0ms overhead) | Database is fully fresh. The CLI directly executes prepared SQLite statements. |
| `1` to `2` dirty files | Automatic Inline Micro-Sync | ~300ms total | The CLI invokes `ast-doc-index --delta` inline for dirty files before running query. Fresh symbols and rules are returned immediately. |
| `3` or more dirty files | Non-Blocking Advisory Notice | Sub-millisecond (0ms overhead) | Large refactor or branch switch detected. The CLI prints a single advisory notice to stderr and executes query immediately without blocking. |

Advisory notice format on stderr:
```text
[ast-doc-graph: N files modified since last index. Run ast-doc-index --delta to refresh]
```

An inline micro-sync that fails (outside a drawer, with no runner, or with no compiler API for a dirty source) prints one line on stderr naming the index's exit code and its first error line, then the query answers from the database as it stands with its own exit code:
```text
[ast-doc-graph: the inline delta index failed (rc 1: Error: ...); answering from the graph as it stands. Run ast-doc-index --delta to refresh]
```

### 8.3 Bypass Flag (--no-sync)
In latency-critical loops, batch processing, or CI scripts where freshness checks are redundant, passing `--no-sync` instructs `graph-query` to bypass the `find -newer` check entirely and proceed immediately to query execution.

### 8.4 Concurrency and Locking Invariants
Because multiple agent subprocesses or developers may run queries concurrently while an inline delta sync writes to SQLite:
* Write-Ahead Logging (`PRAGMA journal_mode = WAL;`): Permits concurrent readers while a single writer updates the database.
* Busy Timeout Configuration (`PRAGMA busy_timeout = 5000;`): Enforced on all SQLite connections (via `-cmd ".timeout 5000"` in `graph-query` and schema pragmas). Readers and writers wait up to 5000ms for busy table locks to release, preventing `SQLITE_BUSY` contention failures.

