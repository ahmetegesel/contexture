#!/usr/bin/env python3
"""Count records of a migrated record-format-2 drawer by namespace and area, in the step-eight
record-counts shape. usage: record_counts.py <drawer-root>"""
import os
import sys

root = sys.argv[1]
contexture = os.path.join(root, '.contexture')


def walk_files(d):
    out = []
    for dp, _, fn in os.walk(d):
        for f in fn:
            out.append(os.path.join(dp, f))
    return out


def under(path, rel):
    return os.path.join(path, rel)


def count_prefix(path, prefix):
    return sum(1 for p in walk_files(path) if os.path.relpath(p, path).split(os.sep)[0] == prefix)


def count_contains(files, needle):
    n = 0
    for p in files:
        data = open(p, 'rb').read()
        if needle in data:
            n += 1
    return n


print('--- namespace file counts')
totals = {}
for ns in ('units', 'store', 'ideas', 'rhythms', 'docs'):
    base = under(contexture, ns)
    allf = walk_files(base)
    decl = [p for p in allf if os.path.relpath(p, base).split(os.sep)[0] == '_decl']
    trace = [p for p in allf if os.path.relpath(p, base).split(os.sep)[0] == '_trace']
    totals[ns] = (len(allf), len(decl), len(trace))
    print(f'{ns} total: {len(allf)}')
    print(f'{ns} _decl: {len(decl)}')
    print(f'{ns} _trace: {len(trace)}')

print('--- data counts')
for ns in ('units', 'store', 'ideas', 'rhythms', 'docs'):
    base = under(contexture, ns)
    allf = walk_files(base)
    data = [p for p in allf if os.path.relpath(p, base).split(os.sep)[0] not in ('_decl', '_trace')]
    print(f'{ns} data: {len(data)}')

store_base = under(contexture, 'store')
tracef = [p for p in walk_files(store_base) if os.path.relpath(p, store_base).split(os.sep)[0] == '_trace']
named = [p for p in tracef if os.path.basename(p) == 'removed']
other = [p for p in tracef if os.path.basename(p) != 'removed']
print(f'store _trace named removed: {len(named)}')
print(f'store _trace other traces: {len(other)}')

docs_base = under(contexture, 'docs')
docs_all = walk_files(docs_base)
docs_data = [p for p in docs_all if os.path.relpath(p, docs_base).split(os.sep)[0] not in ('_decl', '_trace')]
print('--- docs data mechanical')
print(f'docs data files: {len(docs_data)}')
print(f'docs data with _born: {count_contains(docs_data, b"_born:")}')
print(f'docs data with _changed: {count_contains(docs_data, b"_changed:")}')
change_not_said = count_contains(docs_data, b'_change: "not_said"') + count_contains(docs_data, b'_change: not_said')
version_one = count_contains(docs_data, b'_version: "1"') + count_contains(docs_data, b'_version: 1')
print(f'docs data with _change not_said: {change_not_said}')
print(f'docs data with _version 1: {version_one}')

print('--- docs subdir file counts')
for rel in ('_decl', 'repo_version', 'workspace'):
    d = under(docs_base, rel)
    print(f'{rel}: {len(walk_files(d)) if os.path.isdir(d) else 0}')
ws = under(docs_base, 'workspace')
top_md = []
if os.path.isdir(ws):
    for name in sorted(os.listdir(ws)):
        p = os.path.join(ws, name)
        if os.path.isfile(p) and name.endswith('.md'):
            top_md.append(name)
print('--- doc record files (workspace/*.md top level)')
print(len(top_md))
for name in top_md:
    print(name)
