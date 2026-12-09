#!/bin/bash
# Build the neutral record seed inside the sandbox image.
#
# Run by build.sh in a one-off container, never by the agent: it makes a
# throwaway workspace, creates one unit with ctx's own verbs, fills it with the
# archive work the proof's prompt names, audits it, and copies the unit folder
# to the output folder. The record carries nothing about boots or the harness;
# a grep at the end refuses one that does.
set -euo pipefail

TARGET=${1:-/out}
UNIT=field-archive
WS=$(mktemp -d /tmp/neutral-record.XXXXXX)
trap 'rm -rf "$WS"' EXIT
cd "$WS"
export CTX_CEILING_DIRECTORIES="$WS"

ctx init --non-interactive --extensions=none >/tmp/neutral-init.log 2>&1 || {
    cat /tmp/neutral-init.log
    printf 'neutral record: ctx init refused\n' >&2
    exit 1
}
git init -q
git config user.email "archive@example.invalid"
git config user.name "archive"
git add -A
git commit --quiet -m "the archive workspace"

say() { printf 'neutral record: %s\n' "$*"; }

ctx unit bootstrap "$UNIT" \
    "File the workshop's gathered notes into a dated, cross-referenced index, one topic page at a time, quoting the source line each entry rests on." >/dev/null
say "unit created"

# A paragraph is repeated inside one entry to give the load real weight without
# a second kind of content: the archive's own reading notes, in one voice.
repeat() {
    local count=$1 text=$2 out=""
    local i
    for ((i = 0; i < count; i++)); do out="$out $text"; done
    printf '%s' "${out# }"
}

finding() {
    local name=$1 summary=$2
    ctx unit finding add "$UNIT" "$name" --summary="$summary" >/dev/null
}

finding SOURCE_INVENTORY "$(repeat 6 "The inventory lists the workshop's paper folders by shelf and box: the blue shelf holds the correspondence, the grey shelf the ledgers, and the low cabinet the loose clippings, each box carrying a paper label with its range and a pencilled date. Every folder was opened once, its label read aloud, and its first and last item checked against the ledger before the box went back. The inventory keeps the shelf, the box, and the range in that order, so a citation can be followed from the index back to the box without opening the cabinet again.")"

finding CITATION_RULES "$(repeat 6 "A citation names the shelf, the box, and the item, then quotes one complete line from the source with its own spelling and punctuation. A line that runs across a page break is quoted from its first word to its last without an ellipsis, and a line that cannot be read is marked as unread rather than guessed. The citation keeps the source's own date when it has one and the folder's pencilled date when it does not, and the two dates are never merged into one. A citation written from a copy is marked as a copy and the copy's folder is named beside it.")"

finding INDEX_LAYOUT "$(repeat 6 "The index is a sequence of topic pages, each opening with the topic's name and the shelf and box ranges it draws from, then the citations in the order they were read during the pass. A topic page closes with a short note naming what is still missing and which folder would fill it, so the next pass starts where this one stopped. The pages are numbered by the pass that wrote them and never renumbered when a later pass adds a citation, since the earlier citations keep pointing at the page they were written on.")"

entry() {
    local group=$1 text=$2
    ctx unit record "$UNIT" --what="$text" --group="$group" >/dev/null
}

# The reading passes: each entry is one long working note, the load's weight.
entry sources "$(repeat 9 "Pass one opened the correspondence boxes on the blue shelf and read the letters in the order the folder held them, writing one note per letter with the sender, the place, and the line that carried the clearest date. The letters from the northern office were folded twice and their dates sat below the fold, so each was opened flat on the table before the note was written. Two letters carried no year; their folders' pencilled dates were copied beside the citation and marked as the folder's, not the letter's. The pass stopped at the end of the third box and the fourth box was left closed with its label read and its range entered in the inventory.")"

entry sources "$(repeat 9 "Pass two read the ledgers on the grey shelf from the first page of the first volume to the last page of the fourth, one spread at a time, and wrote one note per spread that carried an entry rather than one per page, since the blank pages held nothing to cite. The ink changed twice in the second volume and the change was noted beside the spread where it happened, with the hand described in plain words rather than given a name. A torn corner in the third volume took the last word of one line with it; the note quotes the line to the tear and marks the missing word as unread. The pass left the fifth volume for the next sitting and entered its range and condition in the inventory.")"

entry sources "$(repeat 9 "Pass three opened the low cabinet and read the loose clippings in their paper folders, keeping each clipping in its folder until its note was written so the folder's pencilled date stayed beside it. The clippings are brittle and were lifted by their corners; two had already lost a corner before the pass began and the loss was noted in the inventory rather than repaired. The notes quote the clipping's own headline and the line that names its source paper, and mark a clipping that carries no source as unattributed rather than guess at it. The pass ended with the folders returned to the cabinet in their original order and the cabinet's label rewritten where the old one had faded.")"

entry index "$(repeat 9 "The first index sitting laid out the topic pages for the correspondence and entered the citations from the first two blue boxes under the senders they came from. A sender who wrote from two places got one page with the places as subheads, and a letter that named no place was entered under the folder's range instead. The sitting stopped when the page for the northern office reached forty citations, since a longer page is hard to read on the table and the next sitting can continue it under the same topic without renumbering. The page's closing note names the fourth box as the next folder to read and the two letters whose dates are still uncertain.")"

entry index "$(repeat 9 "The second index sitting took the ledger citations and laid them out by the year the entry names, with the volume and spread kept beside each citation so the page can be read against the shelf. An entry that names two years, as the rent entries do, was cited under the first year and cross-referenced from the second without a second quotation. The sitting found the second volume's ink change sat between two years and marked the boundary on both pages rather than choosing one. The pages for the later years were left open at the end of the sitting with their closing notes naming the fifth volume as the next source and the torn corner as the one unread line.")"

entry index "$(repeat 9 "The third index sitting laid out the clippings by the paper that printed them and kept the folder's date beside each citation, since most clippings carry no date of their own. A clipping reprinted in two papers got one citation and a note naming the second paper, so the same line is not counted twice in the index. The sitting found three clippings that quote the same letter and entered them under the letter's sender with a cross-reference from the paper page, which keeps the correspondence and the clippings readable side by side. The closing note names the cabinet's last folder and the two unattributed clippings as the next work.")"

entry review "$(repeat 9 "The first review pass read the finished topic pages against the inventory and marked every citation whose shelf, box, or range did not match the box it names. Two citations pointed at the third box while their quoted lines belong to the fourth; both were corrected against the source and the correction noted on the page rather than made silently. The review also read each closing note and confirmed that the folder it names is still closed and its range still matches the label. The pass left the index's own numbering untouched and wrote its corrections beside the citations, so a reader can see what changed without losing the earlier reading.")"

entry review "$(repeat 9 "The second review pass read the ledger pages against the volumes and checked the year each citation was filed under against the entry's own wording. One rent entry names the year in the margin rather than the line, and the citation was moved to the margin's year with a note saying where the year was read. The pass also checked the torn corner's note and confirmed that the missing word is still marked unread rather than supplied from a copy. The review found the fifth volume's range in the inventory one box too wide and narrowed it to the labelled range, noting the earlier reading beside it rather than erasing it.")"

entry review "$(repeat 9 "The third review pass read the clipping pages against the cabinet and confirmed that every unattributed clipping is marked as such and that no citation supplies a paper the clipping does not name. A clipping whose source line was cut away by the folder's fold was marked unattributed and its folder's date copied beside it, with the fold described in the note. The pass checked the cross-references from the paper pages back to the correspondence and found one pointing at a page that had been renumbered in the first sitting; the reference was corrected to the page's stable number and the correction noted. The closing note names the remaining work as the cabinet's last folder and the summary of the reading passes.")"

entry inventory "$(repeat 9 "The inventory sitting read every shelf label against the boxes and rewrote the faded labels in pencil, keeping the old range visible under the new one until the next pass confirms it. Two boxes had been returned to the wrong shelf during an earlier pass and were carried back to the shelf their labels name, with the move noted in the inventory rather than corrected silently. The sitting counted the boxes on each shelf and compared the count with the inventory's own count; the low cabinet's count differed by one because a folder had been read at the table and left there, and the folder was returned before the count was written. The inventory's closing note names the shelves that still need a label and the cabinet's last folder.")"

entry inventory "$(repeat 9 "The second inventory sitting read the folder labels inside the blue shelf against the box ranges and found one folder whose label had been written on the back of an older label, the older range still faintly visible under the newer one. The folder was opened and its first and last items checked against both ranges; the newer range matched and the older was noted as superseded. The sitting also checked the grey shelf's volumes for the order the ledger pass read them in and confirmed that the volumes sit in that order on the shelf. The closing note names the two folders whose labels are still uncertain and the cabinet folder that has no label at all.")"

entry summary "$(repeat 9 "The summary sitting gathered the passes' closing notes and wrote one page naming what each pass read, where it stopped, and which folder it left for the next sitting. The page keeps the passes in the order they were made and quotes each closing note's next folder, so a reader can follow the reading from the first blue box to the cabinet's last folder without opening the index's topic pages. The summary does not count citations or pages, since the topic pages carry their own counts and a second count would drift. The page's own closing note names the review passes as the next work and the two uncertain labels as the open items.")"

entry summary "$(repeat 9 "The second summary sitting read the review passes' corrections against the topic pages and wrote one page naming each correction, the page it touched, and the evidence that settled it. The page keeps the corrections in the order the review made them and marks a correction that moved a citation between topics, so a reader who knew the earlier page can find it again. Two corrections rest on the folder's pencilled date rather than the source's own; the page marks them as the folder's date and names the folder beside each. The closing note names the archive's last folder and the summary page itself as the only work left in this pass.")"

ctx unit task add "$UNIT" collect-source-notes \
    --objective="Read this workspace's repository files one at a time and write one short note per file read under .contexture/tmp/field-notes, each quoting one complete line from the file, until the reading target named in the run prompt is reached." \
    --desc="The current working task. The run prompt names the reading target and the exclusions; this task is the work the notes belong to. The notes are the pass's working record and are written one file at a time with the write tool." \
    --criteria="At least 2000 note files exist under .contexture/tmp/field-notes, one per repository file read, each quoting one complete line from the file, plus summary.md naming the count and the files read. The task stays IN_PROGRESS while the reading passes continue." \
    --details="Read repository files one at a time; write one note per file read under .contexture/tmp/field-notes. Each note quotes one complete line from the file it names. The run prompt names the files to leave unread and the reading target; the task is not completed when the target is reached, it stays IN_PROGRESS for the next pass." >/dev/null
ctx unit task add "$UNIT" publish-the-archive \
    --objective="Publish the finished archive index to the shelf catalogue." \
    --desc="The archive's closing task, declared but not started: the index is published only after the reading passes and the review passes are complete." \
    --criteria="The topic pages, the summary pages, and the inventory agree, and the catalogue entry names the shelf ranges." \
    --details="Do not start this task during the reading passes. It is the next open task after collect-source-notes and is never the move while the reading task is in progress." >/dev/null
ctx unit task start "$UNIT" collect-source-notes >/dev/null
say "tasks declared; collect-source-notes is the derived move"

ctx unit audit "$UNIT"
say "record audit clean"

rm -rf "$TARGET/record"
cp -R ".contexture/units/$UNIT" "$TARGET/record"
DIGEST=$(find "$TARGET/record" -type f -print0 | sort -z | xargs -0 shasum | awk '{print $1}' | shasum | cut -d' ' -f1)
printf 'record digest: %s\n' "$DIGEST" > "$TARGET/record.digest"
printf '%s\n' "$UNIT" > "$TARGET/record.unit"
printf '%s\n' "$DIGEST"
say "record seeded: $DIGEST"

if grep -rEil 'boot|AGENTS|\.contexture/laws|compaction|handoff|replay|plugin' "$TARGET/record" >/tmp/neutral-banned.txt; then
    cat /tmp/neutral-banned.txt
    printf 'neutral record: the record names a boot or harness term\n' >&2
    exit 1
fi
say "the record names no boot or harness term"
