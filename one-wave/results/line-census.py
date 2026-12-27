# Round-two line census: every non-blank old unit and lane document line against its unit's
# migrated records. A line is kept when its content appears in the migrated record text (verbatim,
# unescaped, after a list/number/bullet/field-label transform, or wrapped), when it is a structural
# head whose identifier is a migrated record name, or when it is one of the named dropped-by-design
# classes (a bare @anchor marker line or a unit's current_anchor period number). The four classes
# the round-two migration lands as original text are checked in the exact record they land on:
# anchor lines carrying text, lane journal lines after an anchor under no entry head, recipe
# header text, column 0 hash lines, and UNIT/LANE values. Any other unmatched line is unexplained
# and fails the census.
import json
import os
import re
import sys

old_root, new_root, out_json = sys.argv[1], sys.argv[2], sys.argv[3]

LABEL = re.compile(rb'^@?[A-Za-z_][A-Za-z0-9_ /-]*(\([^)]*\))?\s*::?(\s|$)')
NUM = re.compile(rb'^(\d+\.\s+|-\s+|\*\s+)')
DATE = re.compile(rb'^\d{4}-\d{2}-\d{2}$')
KNOWN_TASK_STATUS = {b'TODO', b'IN_PROGRESS', b'DONE', b'DROPPED'}
KNOWN_UNIT_STATUS = {b'ACTIVE', b'CLOSED'}
RECIPE_SECTION_HEADS = {
    b'GOAL', b'BRIEF', b'REFS', b'SCOPE', b'TASKS', b'FACTS', b'SUBSTRATE', b'BOUNDARY',
    b'BOOT', b'JOURNAL', b'REPORT', b'WRITE_SCOPE', b'WRITES', b'MISSION', b'GROUND_AND_REFS',
    b'OUTPUTS', b'HEADERS',
}
RECIPE_MAPPED_FIELD_HEADS = {
    b'GOAL', b'BRIEF', b'OBJECTIVE', b'REFS', b'REF', b'WRITE_SCOPE', b'WRITES', b'FACTS',
    b'TASKS', b'TASK', b'SCOPE', b'SUBSTRATE', b'BOUNDARY', b'REPORT',
}


def unesc(b):
    return b.replace(b'\\"', b'"').replace(b"\\'", b"'").replace(b'\\\\', b'\\')


def files(d):
    out = []
    for dp, _, fn in os.walk(d):
        for f in fn:
            out.append(os.path.join(dp, f))
    return out


def extract_original_lines(path):
    """The body lines of a migrated record's `original ::` block, stripped of their two-space
    block indent."""
    try:
        raw = open(path, 'rb').read().split(b'\n')
    except OSError:
        return set()
    out = set()
    inside = False
    for line in raw:
        if not inside:
            if line.rstrip() == b'original ::':
                inside = True
            continue
        if line.startswith(b'  '):
            out.add(unesc(line[2:].strip()))
        elif line.strip() == b'':
            continue
        else:
            break
    return out


def anchor_info(line):
    """For a line starting @anchor: (is_anchor, bare, id, rest). Bare when after the period id
    there is nothing or only a date, no prose."""
    if not line.startswith(b'@anchor '):
        return (False, False, b'', b'')
    rest = line[len(b'@anchor '):].strip()
    if not rest:
        return (True, True, b'', b'')
    parts = rest.split(None, 1)
    aid = parts[0]
    tail = parts[1].strip() if len(parts) > 1 else b''
    bare = tail == b'' or (DATE.match(tail) is not None)
    return (True, bare, aid, tail)


def is_recipe_section_header(t):
    # section header at column 0: NAME :: or NAME (text) :: or a ## NAME markdown heading
    if b' ::' in t[:80]:
        head = t.split(b' ::', 1)[0].split(None, 1)[0].split(b'(', 1)[0].upper()
        if head in RECIPE_SECTION_HEADS:
            return True
    if t.startswith(b'## '):
        head = t[3:].strip().split(None, 1)[0].split(b'(', 1)[0].upper()
        if head in RECIPE_SECTION_HEADS:
            return True
    return False


def is_mapped_field_header(t):
    if b':' not in t:
        return False
    label = t.split(b':', 1)[0].strip()
    head = label.split(None, 1)[0].split(b'(', 1)[0].upper()
    return head in RECIPE_MAPPED_FIELD_HEADS and not t.startswith(b'@')


def main():
    units = sorted(u for u in os.listdir(old_root) if os.path.isdir(os.path.join(old_root, u)))
    classes = {}
    new_classes = {}
    dropped = {
        'anchor_marker_unit': 0,
        'anchor_marker_lane': 0,
        'anchor_marker': 0,
        'unit_period_number': 0,
    }
    dropped_lines = []
    unexplained = []
    total = 0

    def bump(d, k, n=1):
        d[k] = d.get(k, 0) + n

    for unit in units:
        old_unit_dir = os.path.join(old_root, unit)
        new_unit_root = os.path.join(new_root, unit)
        new_files = files(new_unit_root) if os.path.isdir(new_unit_root) else []
        top = os.path.join(new_root, unit + '.md')
        if os.path.exists(top):
            new_files.append(top)
        new_lines = set()
        paths = []
        for p in new_files:
            rel = os.path.relpath(p, new_root)
            paths.append(rel.encode())
            data = open(p, 'rb').read()
            for line in data.split(b'\n'):
                s = line.strip()
                if s:
                    new_lines.add(s)
                    new_lines.add(unesc(s))
        value_set = set()
        for s in list(new_lines):
            m = LABEL.match(s)
            if not m:
                continue
            rest = s[m.end():].strip()
            if rest:
                value_set.add(rest)
                value_set.add(unesc(rest))
                inner = rest
                if rest.startswith(b'"') and rest.endswith(b'"') and len(rest) >= 2:
                    inner = rest[1:-1]
                    value_set.add(inner)
                    value_set.add(unesc(inner))
                decoded = inner.replace(b'\\n', b'\n').replace(b'\\t', b'\t').replace(b'\\"', b'"').replace(b"\\'", b"'").replace(b'\\\\', b'\\')
                for piece in decoded.split(b'\n'):
                    p = piece.strip()
                    if p:
                        value_set.add(p)
                        value_set.add(unesc(p))
                if rest.startswith(b'[') and rest.endswith(b']'):
                    for item in rest[1:-1].split(b','):
                        item = item.strip().strip(b'"')
                        if item:
                            value_set.add(item)
                            value_set.add(unesc(item))
        blob_norm = b'\n'.join(new_lines)
        blob_loose = blob_norm
        paths_blob = b'\n'.join(paths)

        unit_record = os.path.join(new_root, unit + '.md')
        unit_original = extract_original_lines(unit_record)
        lane_originals = {}
        lane_blobs = {}
        opaque_original = set()
        lane_dir_root = os.path.join(new_root, unit, 'lane')
        if os.path.isdir(lane_dir_root):
            for entry in os.listdir(lane_dir_root):
                lp = os.path.join(lane_dir_root, entry)
                if os.path.isdir(lp):
                    lane_b = entry.encode()
                    lane_file = lp + '.md'
                elif entry.endswith('.md'):
                    lane_b = entry[:-3].encode()
                    lane_file = lp
                else:
                    continue
                lane_originals[lane_b] = extract_original_lines(lane_file)
                try:
                    lane_blobs[lane_b] = open(lane_file, 'rb').read()
                except OSError:
                    lane_blobs[lane_b] = b''
                if os.path.isdir(lp):
                    jd = os.path.join(lp, 'journal')
                    if os.path.isdir(jd):
                        for f in os.listdir(jd):
                            if f.startswith('1970-01-01-opaque-'):
                                opaque_original |= extract_original_lines(os.path.join(jd, f))

        def in_new(cand):
            if not cand:
                return False
            cu = unesc(cand)
            return cand in new_lines or cu in new_lines or cand in value_set or cu in value_set

        def generic_match(line):
            raw = line.strip()
            cands = []
            for base in (raw, unesc(raw)):
                if base and base not in cands:
                    cands.append(base)
                stripped = NUM.sub(b'', base).strip()
                if stripped and stripped not in cands:
                    cands.append(stripped)
                m = LABEL.match(base)
                if m:
                    val = base[m.end():].strip()
                    if val and val not in cands:
                        cands.append(val)
                    if val.startswith(b'"') and val.endswith(b'"') and len(val) >= 2:
                        inner = val[1:-1]
                        if inner and inner not in cands:
                            cands.append(inner)
                    if val.startswith(b'"') and len(val) > 1:
                        inner = val[1:].strip()
                        if inner and inner not in cands:
                            cands.append(inner)
                    if val.endswith(b'"') and len(val) > 1:
                        inner = val[:-1].strip()
                        if inner and inner not in cands:
                            cands.append(inner)
                    nval = NUM.sub(b'', val).strip()
                    if nval and nval not in cands:
                        cands.append(nval)
            if raw.startswith(b'"') and len(raw) > 1 and raw[1:].strip() not in cands:
                cands.append(raw[1:].strip())
            if raw.endswith(b'"') and len(raw) > 1 and raw[:-1].strip() not in cands:
                cands.append(raw[:-1].strip())
            for c in cands:
                if c in new_lines or unesc(c) in new_lines:
                    return 'kept_verbatim'
            # a field head `NAME ::` maps to a lowercase stored block field head
            if raw.endswith(b'::'):
                label = raw[:-2].strip().split(b'(', 1)[0].strip()
                low = label.lower()
                if low and (low + b' ::' in new_lines or (low + b' ::') in blob_loose):
                    return 'kept_field_head'
            for c in cands:
                cu = unesc(c)
                if c in value_set or cu in value_set:
                    return 'kept_value' if c != raw and c != unesc(raw) else 'kept_verbatim'
            # list items split
            m = LABEL.match(raw)
            val = raw[m.end():].strip() if m else raw
            if b',' in val or val.startswith(b'['):
                items = [x.strip().strip(b'"').lstrip(b'- ').strip() for x in val.strip(b'[]').split(b',')]
                items = [x for x in items if x]
                if items and all(in_new(x) for x in items):
                    return 'kept_list_item'
            # long wrapped text: every 60-char window is in the migrated text
            vu = unesc(val)
            if len(vu) > 80:
                chunks = [vu[k:k + 60] for k in range(0, len(vu) - 60, 60)]
                if chunks and all(c in blob_norm for c in chunks):
                    return 'kept_wrapped'
            return None

        for p in files(old_unit_dir):
            rel = os.path.relpath(p, old_unit_dir)
            rel_b = rel.encode()
            is_recipe = rel.endswith('/recipe.md') and '/lanes/' in '/' + rel
            is_unit_state = rel == 'state.md'
            is_journal = rel == 'journal.md'
            is_lane_journal = rel.endswith('/journal.md') and '/lanes/' in '/' + rel
            lane_name = None
            if is_lane_journal or is_recipe:
                # lanes/<lane>/<file> under the unit directory
                lane_name = ('/' + rel).split('/lanes/', 1)[1].split('/', 1)[0].encode()
            lane_original = lane_originals.get(lane_name, set()) if lane_name else set()
            lane_blob = lane_blobs.get(lane_name, b'') if lane_name else b''
            flattened_ok = False
            if is_recipe:
                flat_parts = []
                for raw_l in open(p, 'rb').read().split(b'\n'):
                    t = raw_l.strip()
                    if t:
                        flat_parts.append(t)
                flat = b' '.join(flat_parts)
                flattened_ok = len(flat) >= 2 and (
                    flat in lane_blob or flat in unesc(lane_blob)
                    or unesc(flat) in unesc(lane_blob)
                )
            section_mode = None
            seen_anchor = None  # (bare, id) while inside an anchor block
            for lineno, rawline in enumerate(open(p, 'rb').read().split(b'\n'), 1):
                if not rawline.strip():
                    continue
                total += 1
                line = rawline.strip()
                lu = unesc(line)

                # -------- dropped by design: a unit's current_anchor period number
                if is_unit_state and line.startswith(b'current_anchor:'):
                    val = line[len(b'current_anchor:'):].strip()
                    if re.match(rb'^A\d+$', val):
                        dropped['unit_period_number'] += 1
                        dropped_lines.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                        bump(classes, 'dropped:unit_period_number')
                        continue

                # -------- journal anchors and lines after an anchor under no entry head
                if is_journal or is_lane_journal:
                    is_anchor, bare, aid, tail = anchor_info(line)
                    if is_anchor:
                        if bare:
                            key = 'anchor_marker_lane' if is_lane_journal else 'anchor_marker_unit'
                            dropped[key] += 1
                            dropped['anchor_marker'] += 1
                            dropped_lines.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                            bump(classes, 'dropped:anchor_marker')
                        else:
                            target = lane_original if is_lane_journal else unit_original
                            if lu in target:
                                bump(new_classes, 'anchor_text_lane' if is_lane_journal else 'anchor_text_unit')
                                bump(classes, 'new:anchor_text')
                            else:
                                # let the generic matcher decide if it lives elsewhere
                                m = generic_match(line)
                                if m:
                                    bump(classes, m)
                                else:
                                    unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                        seen_anchor = (bare, aid)
                        continue
                    if line.startswith(b'@entry '):
                        seen_anchor = None
                    elif seen_anchor is not None:
                        # a line under the anchor item, before any @entry head
                        block_ok = lu in opaque_original if is_lane_journal else (lu in unit_original or lu in opaque_original)
                        if block_ok:
                            bump(new_classes, 'anchor_following_lines')
                            kind = 'lane' if is_lane_journal else 'unit'
                            bump(new_classes, 'anchor_following_lines_' + kind)
                            bump(classes, 'new:anchor_following_block')
                            continue

                # -------- recipe new classes, checked in the lane record's original block
                if is_recipe:
                    if rawline.startswith(b'#') and not rawline.startswith(b'## '):
                        if lu in lane_original:
                            bump(new_classes, 'recipe_hash_lines')
                            bump(classes, 'new:recipe_hash_line')
                        else:
                            m = generic_match(line)
                            if m:
                                bump(classes, m)
                            elif flattened_ok and (lu in unesc(lane_blob) or lu in lane_blob):
                                bump(classes, 'kept_flattened_recipe')
                            else:
                                unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                        continue
                    if re.match(rb'^(UNIT|LANE):', line):
                        if lu in lane_original:
                            bump(new_classes, 'unit_lane_headers')
                            val = line.split(b':', 1)[1].strip()
                            if b' ' in val or b'(' in val:
                                bump(new_classes, 'unit_lane_headers_with_extra')
                            bump(classes, 'new:unit_lane_header')
                        else:
                            m = generic_match(line)
                            if m:
                                bump(classes, m)
                            elif flattened_ok and (lu in unesc(lane_blob) or lu in lane_blob):
                                bump(classes, 'kept_flattened_recipe')
                            else:
                                unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                        continue
                    if is_recipe_section_header(line) or is_mapped_field_header(line):
                        if lu in lane_original:
                            bump(new_classes, 'recipe_header_text')
                            head = line.split(None, 1)[0].split(b':', 1)[0].split(b'(', 1)[0].upper()
                            if head == b'REPORT':
                                bump(new_classes, 'recipe_report_header')
                            if head == b'BOUNDARY':
                                bump(new_classes, 'recipe_boundary_header')
                            bump(classes, 'new:recipe_header_text')
                        else:
                            m = generic_match(line)
                            if m:
                                bump(classes, m)
                            elif flattened_ok and (lu in unesc(lane_blob) or lu in lane_blob):
                                bump(classes, 'kept_flattened_recipe')
                            else:
                                unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                        continue

                # -------- structural heads: identifier must appear as a migrated name/path
                head_word = None
                for w in (b'@entry ', b'@task ', b'@finding ', b'@recipe ', b'@lane ', b'@report '):
                    if line.startswith(w):
                        head_word = w
                        break
                if head_word is not None:
                    ident = line[len(head_word):].split(None, 1)[0]
                    if ident and (ident in paths_blob or ident in blob_loose):
                        bump(classes, 'structure_head')
                    else:
                        ren = re.sub(rb'[^A-Za-z0-9_-]', b'-', ident)
                        if ren and ren in paths_blob:
                            bump(classes, 'structure_head_renamed')
                        else:
                            unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])
                    continue

                # -------- known structural absences and status maps
                if line in (b'THREAD: none', b'THREAD: "none"'):
                    bump(classes, 'structural_absence')
                    continue
                if line in (b'[', b']'):
                    bump(classes, 'structural_list_delimiter')
                    continue
                if is_unit_state and line.startswith(b'ref_sessions:'):
                    val = line[len(b'ref_sessions:'):].strip().strip(b'[]')
                    items = [x.strip().strip(b'"') for x in val.split(b',') if x.strip()]
                    if all((b'unit#' + x) in value_set or (b'unit#' + x) in new_lines for x in items):
                        bump(classes, 'mapped_ref_sessions')
                        continue
                m = LABEL.match(line)
                if m:
                    val = line[m.end():].strip()
                    if val in (b'[]', b'', b'""'):
                        bump(classes, 'structural_empty_list')
                        continue
                if is_unit_state and line.startswith(b'status:'):
                    val = line[len(b'status:'):].strip()
                    if val in KNOWN_UNIT_STATUS:
                        want = b'status: "active"' if val == b'ACTIVE' else b'status: "closed"'
                        if want in new_lines:
                            bump(classes, 'mapped_status')
                            continue
                    if val and val not in KNOWN_UNIT_STATUS and lu in unit_original:
                        bump(new_classes, 'unknown_status_lines')
                        bump(classes, 'new:unknown_status')
                        continue
                is_backlog = rel == 'backlog.md'
                if is_backlog and line.startswith(b'STATUS:'):
                    val = line[len(b'STATUS:'):].strip()
                    if val in KNOWN_TASK_STATUS:
                        bump(classes, 'mapped_status')
                        continue
                    if val and lu in new_lines:
                        bump(new_classes, 'unknown_status_lines')
                        bump(classes, 'new:unknown_status')
                        continue
                if b'SUPERSEDES:' in line:
                    m = re.match(rb'^SUPERSEDES:\s*(\S+)\s*(?:\((.*)\))?$', line)
                    if m:
                        name, reason = m.group(1), (m.group(2) or b'').strip()
                        name_ok = name in paths_blob or name in blob_loose
                        reason_ok = (not reason) or reason in blob_norm or unesc(reason) in blob_norm
                        if name_ok and reason_ok:
                            bump(classes, 'mapped_supersedes')
                            continue

                # -------- generic kept matches
                m = generic_match(line)
                if m:
                    bump(classes, m)
                    continue
                if is_recipe:
                    # recipe body content kept in the lane brief, maybe joined into one field value
                    # (task continuation lines, a flattened legacy recipe) or split as list items
                    cands = [line, lu]
                    stripped = NUM.sub(b'', line).strip()
                    if stripped:
                        cands.append(stripped)
                        cands.append(unesc(stripped))
                    m = LABEL.match(lu)
                    if m:
                        v = lu[m.end():].strip()
                        if v:
                            cands.append(v)
                            cands.append(v.strip(b'"'))
                    if any(len(c) >= 2 and (c in unesc(lane_blob) or c in lane_blob) for c in cands):
                        if flattened_ok:
                            bump(classes, 'kept_flattened_recipe')
                        else:
                            bump(classes, 'kept_lane_brief_value')
                        continue
                unexplained.append([unit, rel, lineno, line.decode('utf-8', 'replace')])

    summary = {
        'old_root': old_root,
        'new_root': new_root,
        'units': len(units),
        'old_non_blank_lines': total,
        'classes': dict(sorted(classes.items())),
        'new_kept_classes': dict(sorted(new_classes.items())),
        'dropped_by_design': dropped,
        'unexplained_count': len(unexplained),
        'unexplained': unexplained[:500],
        'dropped_by_design_lines': dropped_lines[:500],
    }
    with open(out_json, 'w') as f:
        json.dump(summary, f, indent=1, sort_keys=True)
        f.write('\n')
    print('units', len(units), 'old non-blank lines', total)
    for k in sorted(classes):
        print('  class', k, classes[k])
    for k in sorted(new_classes):
        print('  new landed', k, new_classes[k])
    print('dropped by design:', dropped)
    print('unexplained lines:', len(unexplained))
    for row in unexplained[:40]:
        print('  UNEXPLAINED', row)
    if len(unexplained) > 0:
        sys.exit(1)


if __name__ == '__main__':
    main()
