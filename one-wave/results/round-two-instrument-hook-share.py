#!/usr/bin/env python3
"""Load bytes and hook share at the final head: full load pages for portable-runtime and the
heaviest active unit unified-ecosystem on the migrated copy, and 5-run medians for page 1 and
the last page with the docs hooks active and off.
usage: hook_share.py <active-root> <hook-off-root> <ctx-bin> <out-dir>"""
import hashlib
import json
import os
import re
import statistics
import subprocess
import sys
import time

active, off, binary, out = sys.argv[1:5]
units = ['portable-runtime', 'unified-ecosystem']
runs = 5
env = os.environ.copy()
env.pop('CTX_ROOT', None)
env.pop('CTX_DIR', None)
env['CTX_CEILING_DIRECTORIES'] = active


def run_once(root, args):
    e = env.copy()
    e['CTX_CEILING_DIRECTORIES'] = root
    t0 = time.perf_counter_ns()
    p = subprocess.run([binary] + args, cwd=root, env=e, capture_output=True)
    t1 = time.perf_counter_ns()
    return (t1 - t0) / 1e6, p.returncode, p.stdout, p.stderr


result = {'ctx_binary': binary, 'runs': runs, 'units': {}}
for unit in units:
    first_ms, first_rc, first_out, first_err = run_once(active, ['unit', 'load', unit, '1'])
    m = re.search(rb'\(page 1 of (\d+)\)', first_out)
    pages = int(m.group(1)) if m else 1
    print(f'unit {unit}: page 1 of {pages}, rc={first_rc}')

    full = bytearray()
    full_err = bytearray()
    full_rc = 0
    for page in range(1, pages + 1):
        args = ['unit', 'load', unit] + ([str(page)] if page > 1 else [])
        ms, rc, so, se = run_once(active, args)
        full_rc = rc
        full.extend(so)
        full_err.extend(se)
    full_name = f'round-two-load-final-{unit}-full.txt'
    full_path = os.path.join(out, full_name)
    with open(full_path, 'wb') as f:
        f.write(full)
    with open(os.path.join(out, f'round-two-load-final-{unit}-full-stderr.txt'), 'wb') as f:
        f.write(full_err)
    print(f'full load {unit}: pages={pages} bytes={len(full)} lines={full.count(bytes([10]))} rc={full_rc} stderr_bytes={len(full_err)}')

    variants = {
        'page1_active': (active, ['unit', 'load', unit, '1'], f'round-two-load-final-{unit}-page1-active.txt'),
        'page1_off': (off, ['unit', 'load', unit, '1'], f'round-two-load-final-{unit}-page1-off.txt'),
        'last_active': (active, ['unit', 'load', unit, str(pages)], f'round-two-load-final-{unit}-last-active.txt'),
        'last_off': (off, ['unit', 'load', unit, str(pages)], f'round-two-load-final-{unit}-last-off.txt'),
    }
    entry = {'pages': pages, 'full_bytes': len(full), 'full_lines': full.count(bytes([10])), 'full_file': full_name, 'variants': {}}
    for name, (root, args, saved) in variants.items():
        walls, rcs, ols, els, nudges = [], [], [], [], []
        saved_bytes = None
        saved_err = None
        for i in range(runs):
            ms, rc, so, se = run_once(root, args)
            walls.append(round(ms, 3))
            rcs.append(rc)
            ols.append(so.count(b'\n'))
            els.append(se.count(b'\n'))
            nudges.append(so.count(b'CONTEXT NUDGE'))
            if i == 0:
                saved_bytes = so
                saved_err = se
        path = os.path.join(out, saved)
        with open(path, 'wb') as f:
            f.write(saved_bytes)
        if name.startswith('last_'):
            with open(os.path.join(out, saved.replace('.txt', '-stderr.txt')), 'wb') as f:
                f.write(saved_err)
        entry['variants'][name] = {
            'workspace': root,
            'args': args,
            'runs_ms': walls,
            'median_ms': round(statistics.median(walls), 3),
            'exit_codes': rcs,
            'stdout_lines': ols,
            'stderr_lines': els,
            'nudge_blocks': nudges,
            'saved_output': saved,
            'saved_bytes': len(saved_bytes),
            'saved_output_sha256': hashlib.sha256(saved_bytes).hexdigest(),
        }
    result['units'][unit] = entry
    for name in variants:
        v = entry['variants'][name]
        print(unit, name, 'median_ms', v['median_ms'], 'lines', v['stdout_lines'][0], 'stderr_lines', v['stderr_lines'][0], 'bytes', v['saved_bytes'], 'nudges', v['nudge_blocks'][0], 'sha', v['saved_output_sha256'][:12])
with open(os.path.join(out, 'round-two-hook-share-final.json'), 'w') as f:
    json.dump(result, f, indent=2)
    f.write('\n')
