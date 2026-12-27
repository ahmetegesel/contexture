#!/usr/bin/env python3
"""Tap the runtime entries of a scratch copy and count storage calls and records for the load
page 1, search, and docs query. usage: tap_probe.py <copy-root> <ctx-binary> <tap-c-source> <out-json>"""
import json
import os
import shutil
import subprocess
import sys

root, binary, tap_c, out_json = sys.argv[1:5]
tapdir = os.path.join(root, '.tapdir-final')
os.makedirs(tapdir, exist_ok=True)
log = os.path.join(root, '.tap-final.jsonl')
entries = [
    '.contexture/storage/scripts/driver-resolver',
    '.contexture/storage/scripts/store-data',
    '.contexture/storage/scripts/driver-behavior',
    '.contexture/storage/scripts/store-clear',
    '.contexture/storage/scripts/store-move',
    '.contexture/modules/unit/scripts/data',
    '.contexture/storage/drivers/posix/driver',
]
tap = os.path.join(tapdir, 'tap-ctx')
subprocess.run(['cc', '-O2', f'-DREAL="{binary}"', f'-DLOG="{log}"', tap_c, '-o', tap], check=True)
saved = []
for e in entries:
    p = os.path.join(root, e)
    if os.path.islink(p):
        target = os.readlink(p)
        saved.append((p, target))
        os.remove(p)
        shutil.copyfile(tap, p)
        os.chmod(p, 0o755)
docs = os.path.join(root, '.contexture/extensions/modules/docs/bin/docs')
docs_saved = None
if os.path.exists(docs):
    docs_saved = open(docs, 'rb').read()
    shutil.copyfile(os.path.join(tapdir, 'tap-docs'), docs) if os.path.exists(os.path.join(tapdir, 'tap-docs')) else None
# build tap-docs with REAL fixed to the saved docs bytes path
real_docs = os.path.join(tapdir, 'docs.real')
if docs_saved is not None:
    open(real_docs, 'wb').write(docs_saved)
    subprocess.run(['cc', '-O2', f'-DREAL="{real_docs}"', f'-DLOG="{log}"', tap_c, '-o', os.path.join(tapdir, 'tap-docs')], check=True)
    shutil.copyfile(os.path.join(tapdir, 'tap-docs'), docs)
    os.chmod(docs, 0o755)

env = os.environ.copy()
env.pop('CTX_ROOT', None)
env.pop('CTX_DIR', None)
env['CTX_CEILING_DIRECTORIES'] = root


def probe(name, argv):
    if os.path.exists(log):
        os.remove(log)
    p = subprocess.run([binary] + argv, cwd=root, env=env, capture_output=True)
    rows = [json.loads(l) for l in open(log) if l.strip()] if os.path.exists(log) else []
    resolvers = [r for r in rows if r['name'] == 'driver-resolver']
    get_calls = [r for r in resolvers if r['argv'] and r['argv'][0] == 'store.get']
    list_calls = [r for r in resolvers if r['argv'] and r['argv'][0] == 'store.list']
    rec_calls = [r for r in resolvers if r['argv'] and r['argv'][0].startswith('record.')]
    by_name = {}
    for r in rows:
        by_name[r['name']] = by_name.get(r['name'], 0) + 1
    return {
        'name': name,
        'argv': argv,
        'rc': p.returncode,
        'stdout_bytes': len(p.stdout),
        'stdout_lines': p.stdout.count(b'\n'),
        'stderr_bytes': len(p.stderr),
        'out_sha256': __import__('hashlib').sha256(p.stdout).hexdigest(),
        'programs': len(rows),
        'by_name': by_name,
        'storage_calls': len(resolvers),
        'store_get_calls': len(get_calls),
        'store_get_keys_asked': sum(r.get('items', 0) for r in get_calls),
        'store_list_calls': len(list_calls),
        'store_list_keys_listed': sum(r.get('items', 0) for r in list_calls),
        'record_calls': len(rec_calls),
        'program_start_ms_estimate': round(len(rows) * 2.6, 1),
    }


result = []
result.append(probe('load_p1_portable', ['unit', 'load', 'portable-runtime', '1']))
result.append(probe('load_p9_portable', ['unit', 'load', 'portable-runtime', '9']))
result.append(probe('search_record', ['unit', 'search', 'record', '--limit=20']))
result.append(probe('docs_query', ['docs', 'query', 'workspace', 'the-record']))
with open(out_json, 'w') as f:
    json.dump(result, f, indent=2)
    f.write('\n')
for r in result:
    print(r['name'], 'rc', r['rc'], 'programs', r['programs'], 'calls', r['storage_calls'], 'get_calls', r['store_get_calls'], 'keys_asked', r['store_get_keys_asked'], 'lists', r['store_list_calls'], 'listed', r['store_list_keys_listed'], 'record_calls', r['record_calls'], 'bytes', r['stdout_bytes'], 'lines', r['stdout_lines'])

# restore
for p, target in saved:
    if os.path.exists(p):
        os.remove(p)
    os.symlink(target, p)
if docs_saved is not None:
    open(docs, 'wb').write(docs_saved)
