#!/usr/bin/env python3
import os
import re
import sys

out = sys.argv[1]


def rc(slug):
    return open(os.path.join(out, f'round-two-verify-{slug}.rc')).read().strip()


def text(slug, ext='out'):
    return open(os.path.join(out, f'round-two-verify-{slug}.{ext}'), errors='replace').read()


lines = []
for slug in ('fmt', 'check-host', 'clippy-host', 'check-windows', 'clippy-windows', 'doc', 'docs-extension', 'test-workspace'):
    lines.append(f'{slug}: rc={rc(slug)}')
tw = text('test-workspace')
rows = re.findall(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;', tw)
lines.append('test-workspace totals: %d result lines, %d passed, %d failed, %d ignored' % (
    len(rows), sum(int(r[1]) for r in rows), sum(int(r[2]) for r in rows), sum(int(r[3]) for r in rows)))
de = text('docs-extension')
rows = re.findall(r'test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored;', de)
lines.append('docs-extension totals: %d result lines, %d passed, %d failed, %d ignored' % (
    len(rows), sum(int(r[1]) for r in rows), sum(int(r[2]) for r in rows), sum(int(r[3]) for r in rows)))
ansi = re.compile(r'\x1b\[[0-9;]*m')
hp = ansi.sub('', text('harness-plugins') + text('harness-plugins', 'err'))
hlines = [l.strip() for l in hp.splitlines() if re.search(r'^\s*\d+ (pass|fail)$|expect\(\) calls|Ran \d+ tests', l)]
lines.append('harness-plugins: rc=%s; %s' % (rc('harness-plugins'), '; '.join(hlines)))
lines.append('typecheck: rc=%s' % rc('typecheck'))
lines.append('closed-list: rc=%s; %s' % (rc('closed-list'), text('closed-list').strip()))
vt = text('vitest-all')
for l in vt.splitlines():
    if re.search(r'^\s*Test Files\s+\d+', l) or re.search(r'^\s*Tests\s+\d+', l):
        lines.append('vitest: ' + l.strip())
lines.append('vitest project lines:')
for l in vt.splitlines():
    if re.match(r'^  [a-z-]+ [0-9.]+ s \(', l):
        lines.append('  ' + l.strip())
tc = text('text-census')
for l in tc.splitlines():
    if l.startswith('totals:') or l.startswith('text-census:') or l.startswith('canonical:'):
        lines.append('text-census: ' + l.strip())
lines.append('text-census: rc=%s' % rc('text-census'))
for slug in ('docs-audit-scratch', 'docs-gate-scratch', 'root-docs-audit', 'root-docs-gate'):
    lines.append(f'{slug}: rc={rc(slug)}')
lines.append('root-docs-hash: ' + open(os.path.join(out, 'round-two-verify-root-docs-hash.txt')).read().strip())
lines.append('root-git-status: ' + open(os.path.join(out, 'round-two-verify-root-git-status.txt')).read().strip())
open(os.path.join(out, 'round-two-verify-summary.txt'), 'w').write('\n'.join(lines) + '\n')
print('\n'.join(lines))
