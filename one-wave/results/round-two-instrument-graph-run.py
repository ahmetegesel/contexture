#!/usr/bin/env python3
"""Graph fresh, query stats, delta, delta2 and hash compare against the old docs backup.
usage: graph_run.py <migrated-root> <base-bin> <out-dir>"""
import hashlib
import json
import os
import subprocess
import sys
import time

root, binary, out = sys.argv[1:4]
env = os.environ.copy()
env.pop('CTX_ROOT', None)
env.pop('CTX_DIR', None)
env['CTX_CEILING_DIRECTORIES'] = root


def run(slug, args):
    t0 = time.perf_counter()
    p = subprocess.run([binary] + args, cwd=root, env=env, capture_output=True)
    secs = time.perf_counter() - t0
    for ext, data in (('stdout', p.stdout), ('stderr', p.stderr)):
        with open(os.path.join(out, f'round-two-graph-final-{slug}-{ext}.txt'), 'wb') as f:
            f.write(data)
    with open(os.path.join(out, f'round-two-graph-final-{slug}-rc.txt'), 'w') as f:
        f.write(f'{p.returncode}\n')
    return secs, p.returncode, len(p.stdout), len(p.stderr)


graph = os.path.join(root, '.contexture', 'cache', 'ast-doc-graph', 'graph.json')


def gstat():
    if not os.path.exists(graph):
        return ('absent', 0, 0)
    h = hashlib.sha256(open(graph, 'rb').read()).hexdigest()
    st = os.stat(graph)
    return (h, st.st_size, int(st.st_mtime))


lines = []
t, rc, so, se = run('fresh', ['ast-doc-graph', 'index', '--repo-root', '.', '--clean'])
h1, s1, m1 = gstat()
lines.append(f'fresh_rc: {rc}')
lines.append(f'fresh_seconds: {t:.3f}')
lines.append(f'graph_sha_after_fresh: {h1}')
lines.append(f'graph_size_after_fresh: {s1}')
lines.append(f'graph_mtime_after_fresh: {m1}')
t, rc, so, se = run('query-stats', ['ast-doc-graph', 'query', 'stats'])
lines.append(f'query_stats_rc: {rc}')
t, rc, so, se = run('delta', ['ast-doc-graph', 'index', '--repo-root', '.', '--delta'])
h2, s2, m2 = gstat()
lines.append(f'delta_rc: {rc}')
lines.append(f'delta_seconds: {t:.3f}')
lines.append(f'graph_sha_after_delta: {h2}')
lines.append(f'graph_size_after_delta: {s2}')
lines.append(f'graph_mtime_after_delta: {m2}')
lines.append(f'delta_stdout_bytes: {so}')
lines.append(f'delta_stderr_bytes: {se}')
t, rc, so, se = run('delta2', ['ast-doc-graph', 'index', '--repo-root', '.', '--delta'])
h3, s3, m3 = gstat()
lines.append(f'delta2_rc: {rc}')
lines.append(f'delta2_seconds: {t:.3f}')
lines.append(f'graph_sha_after_delta2: {h3}')
lines.append(f'graph_size_after_delta2: {s3}')
lines.append(f'graph_mtime_after_delta2: {m3}')
lines.append(f'delta2_stdout_bytes: {so}')
lines.append(f'delta2_stderr_bytes: {se}')

# hash compare: old backup docs vs docs read --hash vs graph indexed_files
old_docs_dir = os.path.join(root, '.contexture', 'backups')
# caller passes backup via env GRAPH_BACKUP for the old docs folder
backup = os.environ.get('GRAPH_BACKUP', '')
hash_out = os.path.join(out, 'round-two-final-post-docs-read-hash-workspace-stdout.txt')
read_hashes = {}
for line in open(hash_out, 'r', encoding='utf-8'):
    parts = line.rstrip('\n').split('\t')
    if len(parts) == 2:
        read_hashes[parts[0]] = parts[1]
gj = json.load(open(graph, 'r', encoding='utf-8'))
indexed = {}
# graph.json layout: indexed_files mapping address -> sha256
docs_entries = gj.get('indexed_files') or gj.get('docs') or []
if isinstance(docs_entries, dict):
    for k, v in docs_entries.items():
        if isinstance(v, str):
            indexed[k] = v
        elif isinstance(v, dict) and 'sha256' in v:
            indexed[k] = v['sha256']
elif isinstance(docs_entries, list):
    for item in docs_entries:
        if isinstance(item, dict):
            addr = item.get('address') or item.get('path') or item.get('file')
            sha = item.get('sha256') or item.get('hash')
            if addr and sha:
                indexed[addr] = sha
compare_lines = []
old_differs = 0
graph_equals = 0
for key in sorted(read_hashes):
    slug = key.split('/')[-1][:-3] if key.endswith('.md') else key.split('/')[-1]
    repo = key.split('/')[1] if '/' in key else 'workspace'
    old_path = os.path.join(backup, 'extensions', 'docs', 'workspace', slug)
    old_sha = hashlib.sha256(open(old_path, 'rb').read()).hexdigest() if os.path.exists(old_path) else 'missing'
    rh = read_hashes[key]
    gh = indexed.get(key)
    differs = old_sha != rh
    equals = gh == rh
    if differs:
        old_differs += 1
    if equals:
        graph_equals += 1
    compare_lines.append(f'{key}\told_backup_sha256={old_sha}\tdocs_read_hash={rh}\tgraph_hash={gh}\tgraph_mode=read\told_differs={str(differs).lower()}\tgraph_equals_read={str(equals).lower()}')
compare_lines.append(f'totals: old_docs={len(read_hashes)} graph_indexed_doc_entries={len(indexed)} old_differs_from_new={old_differs} graph_equals_docs_read={graph_equals}')
with open(os.path.join(out, 'round-two-graph-hash-compare-final.txt'), 'w') as f:
    f.write('\n'.join(compare_lines) + '\n')
with open(os.path.join(out, 'round-two-graph-stats-final.txt'), 'w') as f:
    f.write('\n'.join(lines) + '\n')
print('\n'.join(lines))
print(compare_lines[-1])
