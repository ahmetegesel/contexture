#!/usr/bin/env python3
"""Backup inventory and byte-equal sample for a migration backup, in the step-eight shape.
usage: backup_inventory.py <backup-dir> <old-copy-root> <migrated-root>"""
import hashlib
import os
import sys

backup, old_root, migrated = sys.argv[1:4]


def files(d):
    out = []
    for dp, _, fn in os.walk(d):
        for f in fn:
            out.append(os.path.join(dp, f))
    return out


def sha(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(65536), b''):
            h.update(chunk)
    return h.hexdigest()


allf = files(backup)
records = [p for p in allf if os.path.relpath(p, backup).split(os.sep)[0] == 'records']
unit_rec = [p for p in records if os.path.relpath(p, backup).split(os.sep)[1:2] == ['unit']]
ideas_rec = [p for p in records if os.path.relpath(p, backup).split(os.sep)[1:2] == ['ideas']]
store_rec = [p for p in records if os.path.relpath(p, backup).split(os.sep)[1:2] == ['store']]
old_docs = [p for p in allf if os.path.relpath(p, backup).split(os.sep)[:3] == ['extensions', 'docs', 'workspace']]
old_rhythms = [p for p in allf if os.path.relpath(p, backup).split(os.sep)[0] == 'old-rhythms']
modules = [p for p in allf if os.path.relpath(p, backup).split(os.sep)[0] == 'modules']

print(f'backup_dir: {os.path.basename(backup.rstrip("/"))}')
print(f'backup_total_files: {len(allf)}')
print(f'backup_records_files: {len(records)}')
print(f'backup_records_unit_files: {len(unit_rec)}')
print(f'backup_records_ideas_files: {len(ideas_rec)}')
print(f'backup_records_store_files: {len(store_rec)}')
print(f'backup_old_docs_files: {len(old_docs)}')
print(f'backup_old_rhythms_files: {len(old_rhythms)}')
print(f'backup_modules_files: {len(modules)}')
print('--- old docs list')
for p in sorted(old_docs):
    print(os.path.relpath(p, os.path.join(backup, 'extensions', 'docs')))
print('--- old rhythms list')
for p in sorted(old_rhythms):
    print(os.path.relpath(p, backup))
print('--- byte-equal sample the-record')
src = os.path.join(old_root, '.contexture', 'docs', 'workspace', 'the-record.md')
bak = os.path.join(backup, 'extensions', 'docs', 'workspace', 'the-record')
print(f'backup_the-record_sha256: {sha(bak)}')
print(f'source_the-record_sha256: {sha(src)}')
print(f'cmp_rc: {0 if open(src, "rb").read() == open(bak, "rb").read() else 1}')
print('config_after:')
print(open(os.path.join(migrated, '.contexture', 'config')).read().rstrip())
print('config_before_sha256:', sha(os.path.join(backup, 'config.before')))
print('manifest_present:', os.path.exists(os.path.join(backup, 'MANIFEST')))
