#!/usr/bin/env python3
"""One-drawer timings for the round-two report: run the old ctx 0.96.0 on a format-1 copy of the
master workspace and the branch ctx on a migrated copy of the same drawer, logging every run and
printing medians, page counts, bytes, and ratios.

usage: round-two-timings.py <old-root> <new-root> <old-bin> <new-bin> <out-prefix> [runs]
writes <out-prefix>-raw.jsonl, <out-prefix>-summary.json, <out-prefix>-table.txt
"""
import hashlib
import json
import os
import statistics
import subprocess
import sys
import time

if len(sys.argv) not in (6, 7):
    raise SystemExit(__doc__)
old_root, new_root, old_bin, new_bin, out_prefix = sys.argv[1:6]
runs = int(sys.argv[6]) if len(sys.argv) == 7 else 6

PLAIN = [
    ('page1-portable-runtime', ['unit', 'load', 'portable-runtime']),
    ('page1-unified-ecosystem', ['unit', 'load', 'unified-ecosystem']),
    ('search-record', ['unit', 'search', 'record', '--limit=20']),
    ('docs-query-the-record', ['docs', 'query', 'workspace', 'the-record']),
    ('version', ['--version']),
]
FULL = [
    ('fullload-portable-runtime', 'portable-runtime'),
    ('fullload-unified-ecosystem', 'unified-ecosystem'),
]


def env_for(root):
    env = os.environ.copy()
    env.pop('CTX_ROOT', None)
    env.pop('CTX_DIR', None)
    env['CTX_CEILING_DIRECTORIES'] = root
    return env


def run_once(binary, root, argv):
    env = env_for(root)
    t0 = time.perf_counter_ns()
    p = subprocess.run([binary] + argv, cwd=root, env=env, capture_output=True)
    t1 = time.perf_counter_ns()
    return t0, t1, p


def full_load(binary, root, unit):
    page = 1
    pages = []
    total_ms = 0.0
    total_bytes = 0
    total_lines = 0
    h = hashlib.sha256()
    rc_any = 0
    while True:
        argv = ['unit', 'load', unit] + ([str(page)] if page > 1 else [])
        t0, t1, p = run_once(binary, root, argv)
        ms = (t1 - t0) / 1e6
        out = p.stdout
        lines = out.count(b'\n')
        first = out.split(b'\n', 1)[0].decode('utf8', 'replace')
        total_ms += ms
        total_bytes += len(out)
        total_lines += lines
        h.update(out)
        rc_any = rc_any or p.returncode
        pages.append({
            'page': page,
            'ms': round(ms, 3),
            'bytes': len(out),
            'lines': lines,
            'rc': p.returncode,
            'stderr_bytes': len(p.stderr),
            'first_line': first,
        })
        txt = out.decode('utf8', 'replace')
        if p.returncode != 0 or txt.startswith('LOAD COMPLETE'):
            break
        page += 1
        if page > 60:
            break
    return {
        'wall_ms': round(total_ms, 3),
        'bytes': total_bytes,
        'lines': total_lines,
        'pages': len(pages),
        'rc': rc_any,
        'out_sha256': h.hexdigest(),
        'page_detail': pages,
    }


raw_path = out_prefix + '-raw.jsonl'
with open(raw_path, 'w', encoding='utf8') as raw:
    def emit(rec):
        raw.write(json.dumps(rec, sort_keys=True) + '\n')

    all_records = []
    for label, root, binary in [('old', old_root, old_bin), ('new', new_root, new_bin)]:
        for probe, argv in PLAIN:
            for r in range(runs):
                t0, t1, p = run_once(binary, root, argv)
                rec = {
                    'build': label,
                    'binary': binary,
                    'root': root,
                    'probe': probe,
                    'run': r + 1,
                    'warmup': r == 0,
                    'wall_ms': round((t1 - t0) / 1e6, 3),
                    'rc': p.returncode,
                    'bytes': len(p.stdout),
                    'lines': p.stdout.count(b'\n'),
                    'stderr_bytes': len(p.stderr),
                    'out_sha256': hashlib.sha256(p.stdout).hexdigest(),
                    'first_line': p.stdout.split(b'\n', 1)[0].decode('utf8', 'replace'),
                }
                emit(rec)
                all_records.append(rec)
        for probe, unit in FULL:
            for r in range(runs):
                res = full_load(binary, root, unit)
                rec = {
                    'build': label,
                    'binary': binary,
                    'root': root,
                    'probe': probe,
                    'run': r + 1,
                    'warmup': r == 0,
                    'unit': unit,
                    **res,
                }
                emit(rec)
                all_records.append(rec)

summary = {}
for label in ('old', 'new'):
    summary[label] = {}
    for probe in [p for p, _ in PLAIN] + [p for p, _ in FULL]:
        recs = [r for r in all_records if r['build'] == label and r['probe'] == probe]
        measured = [r for r in recs if not r['warmup']]
        med = statistics.median([r['wall_ms'] for r in measured]) if measured else 0.0
        entry = {
            'runs': len(recs),
            'warmup_ms': recs[0]['wall_ms'] if recs else None,
            'measured_runs': len(measured),
            'median_ms': round(med, 3),
            'walls_ms': [r['wall_ms'] for r in recs],
            'rcs': [r['rc'] for r in recs],
        }
        if 'page_detail' in recs[0]:
            first = recs[0]
            entry['pages'] = first['pages']
            entry['bytes'] = first['bytes']
            entry['lines'] = first['lines']
            entry['out_sha256'] = first['out_sha256']
            entry['all_bytes_equal'] = len({r['bytes'] for r in recs}) == 1
            entry['all_shas_equal'] = len({r['out_sha256'] for r in recs}) == 1
            entry['page_ms_first_run'] = [pt['ms'] for pt in first['page_detail']]
        else:
            entry['bytes'] = recs[0]['bytes']
            entry['lines'] = recs[0]['lines']
            entry['all_bytes_equal'] = len({r['bytes'] for r in recs}) == 1
            entry['all_shas_equal'] = len({r['out_sha256'] for r in recs}) == 1
        summary[label][probe] = entry

ratios = {}
for probe in summary['old']:
    o = summary['old'][probe]
    n = summary['new'][probe]
    ratios[probe] = {
        'median_ms_ratio_new_over_old': round(n['median_ms'] / o['median_ms'], 3) if o['median_ms'] else None,
        'bytes_ratio_new_over_old': round(n['bytes'] / o['bytes'], 3) if o['bytes'] else None,
        'old_median_ms': o['median_ms'],
        'new_median_ms': n['median_ms'],
        'old_bytes': o['bytes'],
        'new_bytes': n['bytes'],
    }

summary_doc = {
    'old_root': old_root,
    'new_root': new_root,
    'old_bin': old_bin,
    'new_bin': new_bin,
    'runs_per_probe': runs,
    'note': 'median over runs 2..runs; run 1 is logged as warmup separately; wall times from untapped runs; bytes and page details read from stdout',
    'builds': summary,
    'ratios': ratios,
}
with open(out_prefix + '-summary.json', 'w', encoding='utf8') as f:
    json.dump(summary_doc, f, indent=2, sort_keys=True)
    f.write('\n')

lines = []
lines.append('ONE-DRAWER TIMINGS: old ctx 0.96.0 format 1 copy versus branch ctx migrated copy')
lines.append('old root: ' + old_root)
lines.append('new root: ' + new_root)
lines.append('old binary: ' + old_bin)
lines.append('new binary: ' + new_bin)
lines.append('runs per probe: %d; medians over runs 2..%d; run 1 logged as warmup; raw log %s' % (runs, runs, os.path.basename(raw_path)))
lines.append('')
lines.append('WALL TIME (ms)')
lines.append('%-28s %12s %12s %10s %10s %10s' % ('probe', 'old median', 'new median', 'new/old', 'old warm', 'new warm'))
for probe in summary['old']:
    o = summary['old'][probe]
    n = summary['new'][probe]
    ratio = ratios[probe]['median_ms_ratio_new_over_old']
    lines.append('%-28s %12.3f %12.3f %10s %10.3f %10.3f' % (
        probe, o['median_ms'], n['median_ms'], ('%.3fx' % ratio) if ratio is not None else '-', o['warmup_ms'] or 0.0, n['warmup_ms'] or 0.0))
lines.append('')
lines.append('LOAD SIZE AND PAGES (bytes and lines from stdout; same for every run when all_bytes_equal is true)')
lines.append('%-28s %10s %8s %10s %8s %10s %10s' % ('probe', 'old bytes', 'old pages', 'old lines', 'new bytes', 'new pages', 'new lines'))
for probe in summary['old']:
    o = summary['old'][probe]
    n = summary['new'][probe]
    lines.append('%-28s %10d %8s %10d %10d %10s %10d' % (
        probe, o['bytes'], str(o.get('pages', '-')), o['lines'], n['bytes'], str(n.get('pages', '-')), n['lines']))
lines.append('')
lines.append('RATIOS new/old')
for probe in summary['old']:
    r = ratios[probe]
    lines.append('%-28s ms %8s  bytes %8s  (old %.3f ms -> new %.3f ms; old %d B -> new %d B)' % (
        probe,
        ('%.3fx' % r['median_ms_ratio_new_over_old']) if r['median_ms_ratio_new_over_old'] is not None else '-',
        ('%.3fx' % r['bytes_ratio_new_over_old']) if r['bytes_ratio_new_over_old'] is not None else '-',
        r['old_median_ms'], r['new_median_ms'], r['old_bytes'], r['new_bytes']))
lines.append('')
lines.append('FULL LOAD PAGE DETAIL (first run; page bytes and ms)')
for probe in [p for p, _ in FULL]:
    for label in ('old', 'new'):
        entry = summary[label][probe]
        lines.append('%s %s pages=%s bytes=%s sha256=%s' % (label, probe, entry['pages'], entry['bytes'], entry['out_sha256']))
        rec = next(r for r in all_records if r['build'] == label and r['probe'] == probe and r['run'] == 1)
        lines.append('  ' + ' '.join('p%d=%dB/%.1fms' % (pt['page'], pt['bytes'], pt['ms']) for pt in rec['page_detail']))
with open(out_prefix + '-table.txt', 'w', encoding='utf8') as f:
    f.write('\n'.join(lines) + '\n')

print('\n'.join(lines))
