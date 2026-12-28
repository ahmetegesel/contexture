#!/usr/bin/env python3
import json
import sys

p = sys.argv[1]
d = json.load(open(p))
n = 0
for r in d['testResults']:
    for a in r['assertionResults']:
        if a.get('status') == 'skipped':
            n += 1
            rel = r['name'].split('/tests/')[-1]
            print(rel + ' :: ' + a.get('fullName', ''))
print('total skipped: %d; passed: %d; failed: %d; total tests: %d' % (n, d['numPassedTests'], d['numFailedTests'], d['numTotalTests']))
