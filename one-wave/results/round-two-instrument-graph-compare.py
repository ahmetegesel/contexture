#!/usr/bin/env python3
"""Hash compare for the graph: old backup docs, docs read --hash, and graph indexed_files.
usage: graph_compare.py <migrated-root> <backup-dir> <out-dir>"""
import hashlib
import json
import os
import sys

root, backup, out = sys.argv[1:4]
graph = os.path.join(root, '.contexture', 'cache', 'ast-doc-graph', 'graph.json')
gj = json.load(open(graph, 'r', encoding='utf-8'))
indexed = {}
for k, v in (gj.get('indexed_files') or {}).items():
    if isinstance(v, str):
        indexed[k] = v
    elif isinstance(v, dict):
        indexed[k] = v.get('hash') or v.get('sha256')
read_hashes = {}
for line in open(os.path.join(out, 'round-two-final-post-docs-read-hash-workspace-stdout.txt'), 'r', encoding='utf-8'):
    parts = line.rstrip('\n').split('\t')
    if len(parts) == 2:
        read_hashes[parts[0]] = parts[1]
lines = []
old_differs = 0
graph_equals = 0
for key in sorted(read_hashes):
    repo, slug = key.split('/')[1], key.split('/')[-1][:-3]
    old_path = os.path.join(backup, 'extensions', 'docs', 'workspace', slug)
    old_sha = hashlib.sha256(open(old_path, 'rb').read()).hexdigest() if os.path.exists(old_path) else 'missing'
    rh = read_hashes[key]
    gh = indexed.get(key)
    differs = old_sha != rh
    equals = gh == rh
    old_differs += 1 if differs else 0
    graph_equals += 1 if equals else 0
    lines.append(f'{key}\told_backup_sha256={old_sha}\tdocs_read_hash={rh}\tgraph_hash={gh}\tgraph_mode=read\told_differs={str(differs).lower()}\tgraph_equals_read={str(equals).lower()}')
lines.append(f'totals: old_docs={len(read_hashes)} graph_indexed_doc_entries={len(indexed)} old_differs_from_new={old_differs} graph_equals_docs_read={graph_equals}')
with open(os.path.join(out, 'round-two-graph-hash-compare-final.txt'), 'w') as f:
    f.write('\n'.join(lines) + '\n')
print(lines[-1])
