#!/usr/bin/env python3
import json
import os
import sys

out = sys.argv[1]
s = json.load(open(os.path.join(out, 'round-two-timings-final-summary.json')))
h = json.load(open(os.path.join(out, 'round-two-hook-share-final.json')))
ob = s['builds']['old']
nb = s['builds']['new']
lines = []
for unit in ('portable-runtime', 'unified-ecosystem'):
    o = ob['fullload-' + unit]
    n = nb['fullload-' + unit]
    lines.append(
        'unit %s whole load: old %d B in %d pages %d lines; new %d B in %d pages %d lines; new/old %.3fx'
        % (unit, o['bytes'], o['pages'], o['lines'], n['bytes'], n['pages'], n['lines'], n['bytes'] / o['bytes'])
    )
    op = ob['page1-' + unit]
    np = nb['page1-' + unit]
    lines.append(
        'unit %s page 1: old %d B %d lines; new %d B %d lines; new/old %.3fx'
        % (unit, op['bytes'], op['lines'], np['bytes'], np['lines'], np['bytes'] / op['bytes'])
    )
    lines.append(
        'unit %s wall: page1 old %.3f -> new %.3f ms %.3fx; whole old %.3f -> new %.3f ms %.3fx'
        % (unit, op['median_ms'], np['median_ms'], np['median_ms'] / op['median_ms'],
           o['median_ms'], n['median_ms'], n['median_ms'] / o['median_ms'])
    )
    lines.append('unit %s full sha256: old %s; new %s' % (unit, o['out_sha256'], n['out_sha256']))
lines.append('')
lines.append('timings ratios other probes:')
for p in ('search-record', 'docs-query-the-record', 'version'):
    lines.append(
        '  %s: old %.3f -> new %.3f ms; ms ratio %.3fx; bytes old %d new %d'
        % (p, ob[p]['median_ms'], nb[p]['median_ms'], nb[p]['median_ms'] / ob[p]['median_ms'], ob[p]['bytes'], nb[p]['bytes'])
    )
lines.append('')
lines.append('hook share:')
for unit, entry in h['units'].items():
    lines.append('unit %s: pages %d; full %d B %d lines (%s)' % (unit, entry['pages'], entry['full_bytes'], entry['full_lines'], entry['full_file']))
    for vn in ('page1_active', 'page1_off', 'last_active', 'last_off'):
        v = entry['variants'][vn]
        lines.append(
            '  %s: median %.3f ms; lines %d; stderr_lines %d; bytes %d; nudges %d; sha %s'
            % (vn, v['median_ms'], v['stdout_lines'][0], v['stderr_lines'][0], v['saved_bytes'], v['nudge_blocks'][0], v['saved_output_sha256'])
        )
    pa = entry['variants']['page1_active']['median_ms']
    po = entry['variants']['page1_off']['median_ms']
    la = entry['variants']['last_active']['median_ms']
    lo = entry['variants']['last_off']['median_ms']
    lines.append(
        '  page1 active-off %.3f ms; last active-off %.3f ms ratio %.3fx; extra lines %d; extra bytes %d'
        % (pa - po, la - lo, la / lo,
           entry['variants']['last_active']['stdout_lines'][0] - entry['variants']['last_off']['stdout_lines'][0],
           entry['variants']['last_active']['saved_bytes'] - entry['variants']['last_off']['saved_bytes'])
    )
with open(os.path.join(out, 'round-two-load-bytes-final.txt'), 'w') as f:
    f.write('\n'.join(lines) + '\n')
print('\n'.join(lines))
