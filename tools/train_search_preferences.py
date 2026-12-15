"""Train a small offline preference ranker for reviewing local-model search proposals.

Only fictional jobs enter training. Never filters results, changes profile facts,
runs a search, or updates a model installation. Weights belong to this reranker.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import tempfile

# Each label distinguishes a supported search from an adjacent, unsupported one.
# Split entire job families before generating preference pairs.
TRAIN = (
    ('bookkeeper', 'accounts assistant', 'reconciliation', 'tax lawyer'),
    ('technical writer', 'documentation specialist', 'user guides', 'copywriter'),
    ('procurement officer', 'purchasing agent', 'supplier sourcing', 'sales representative'),
    ('bicycle mechanic', 'bike technician', 'wheel repairs', 'automotive technician'),
    ('copy editor', 'proofreader', 'manuscript editing', 'journalist'),
    ('payroll clerk', 'payroll administrator', 'timesheets', 'financial analyst'),
    ('pastry chef', 'pastry cook', 'dessert preparation', 'restaurant manager'),
    ('localisation tester', 'localization tester', 'translation testing', 'interpreter'),
    ('park ranger', 'park warden', 'trail maintenance', 'landscape architect'),
    ('graphic designer', 'visual designer', 'print layout', 'video editor'),
    ('customer support agent', 'customer service representative', 'ticket handling', 'sales manager'),
    ('audio engineer', 'sound technician', 'live mixing', 'broadcast presenter'),
    ('receptionist', 'front desk clerk', 'appointment scheduling', 'office director'),
    ('sewing machinist', 'sewing machine operator', 'garment construction', 'fashion designer'),
    ('electrician', 'electrical installer', 'residential wiring', 'electronics engineer'),
    ('data analyst', 'reporting analyst', 'dashboard design', 'machine learning engineer'),
)
TEST = (
    ('museum guide', 'gallery guide', 'visitor tours', 'art curator'),
    ('gardener', 'groundskeeper', 'plant care', 'forestry manager'),
    ('math tutor', 'mathematics tutor', 'algebra instruction', 'school principal'),
    ('web designer', 'website designer', 'responsive design', 'database administrator'),
    ('hotel housekeeper', 'room attendant', 'room cleaning', 'hotel manager'),
    ('barista', 'coffee maker', 'espresso preparation', 'cafe owner'),
)
# These contrasts do not reuse the generator. Include misleading overlap and
# synonyms to expose cases a surface-level scorer cannot resolve.
CHALLENGE = (
    (['Diagnosed faults in vehicles.'], 'Find jobs repairing cars.',
     'automotive mechanic', 'vehicles sales'),
    (['Worked with Java, not JavaScript.'], 'Java jobs',
     'Java developer', 'JavaScript developer'),
    (['Managed ticket queues, not people.'], 'Support jobs',
     'support specialist', 'support manager'),
    (['Budget forecasting and reporting.'], 'No sales jobs',
     'financial planner', 'sales forecasting'),
    (['Built systems in C++.'], 'C++ work',
     'C++ developer', 'C# developer'),
    (['Planned lessons and taught English.'], 'Teaching jobs',
     'English teacher', 'senior English teacher'),
    (['Registered nurse in a hospital.'], 'No management positions.',
     'staff nurse', 'hospital management'),
    (['Calibrated measuring instruments.'], 'London only',
     'calibration technician London', 'instrument technician Seattle'),
)
FEATURES = ('evidence_precision', 'evidence_coverage', 'requested_overlap',
            'unrequested_scope', 'excess_words', 'generic_only', 'excluded_phrase')
FILLER = set('a an the and for with in of to i as or work looking roles positions jobs job careers hiring vacancies'.split())
SCOPE = set('junior senior principal manager director architect lead remote hybrid onsite'.split())


def words(text):
    """Keep punctuation within technology names and fold case for comparison."""
    return set(re.findall(r'[\w][\w+#]*', text.casefold())) - FILLER


def features(facts, instructions, query):
    """Extract generic overlap and scope features, without role-specific rules."""
    evidence = words(' '.join(facts))
    exclusions = re.compile(r'\b(?:no|not|avoid|exclude|without)\s+([^.,;\n]+)', re.I)
    excluded = [words(part) for part in exclusions.findall(instructions)]
    requested = words(exclusions.sub('', instructions))
    tokens = words(query)
    available = evidence | requested
    return (len(tokens & available) / max(1, len(tokens)),
            len(tokens & evidence) / max(1, len(evidence)),
            len(tokens & requested) / max(1, len(requested)),
            float(bool((tokens & SCOPE) - available)),
            max(0, len(tokens) - 6) / 6, float(not tokens),
            float(any(part and part <= tokens for part in excluded)))


def examples(families, locations):
    """Yield labelled, fully fictional search phrase preferences with their source facts."""
    for role, alias, skill, adjacent in families:
        facts = [f'Worked as a {role} and {alias} with experience in {skill}.']
        for place in locations:
            instruction = f'Looking for {role} positions {place}'.strip()
            for good in (f'{role} {place}'.strip(), f'{alias} jobs', f'{role} {skill}'):
                for bad in (f'{adjacent} {place}'.strip(), f'senior {good}', 'jobs hiring',
                            f'{role} {adjacent}', f'{good} {adjacent} worldwide opportunities'):
                    yield dict(facts=facts, instructions=instruction, chosen=good, rejected=bad)
                for modifier in ('night shift', 'weekend', 'freelance', 'contract'):
                    yield dict(facts=facts, instructions=f'{instruction}. Avoid {modifier} roles.',
                               chosen=good, rejected=f'{role} {modifier}')


def margin(row):
    """Return one pairwise feature difference, preferred minus rejected."""
    left, right = (features(row['facts'], row['instructions'], row[key])
                   for key in ('chosen', 'rejected'))
    return tuple(a - b for a, b in zip(left, right, strict=True))


def fit(rows, epochs=100):
    """Fit deterministic L2-regularized pairwise logistic weights by full-batch descent."""
    pairs = [margin(row) for row in rows]
    if not pairs or epochs < 1:
        raise ValueError('Training needs examples and positive epochs')
    weights = [0.] * len(FEATURES)
    for _ in range(epochs):
        gradient = [0.] * len(weights)
        for pair in pairs:
            scale = 1 / (1 + math.exp(sum(x * w for x, w in zip(pair, weights, strict=True))))
            for i, x in enumerate(pair):
                gradient[i] += x * scale
        weights = [w + 0.5 * (g / len(pairs) - 0.01 * w)
                   for g, w in zip(gradient, weights, strict=True)]
    return weights


def rank(weights, facts, instructions, queries):
    """Return indices in preference order, keeping all queries and stable ties."""
    def score(index):
        values = features(facts, instructions, queries[index])
        return sum(x * w for x, w in zip(values, weights, strict=True))
    return sorted(range(len(queries)), key=score, reverse=True)


def train():
    """Return training rows and a report. Evaluation families never enter fitting."""
    rows = list(examples(TRAIN, ('', 'in Lyon', 'in Warsaw', 'in Toronto', 'in Osaka', 'in Lima')))
    test = list(examples(TEST, ('', 'in Quito', 'in Leeds')))
    weights = fit(rows)
    margins = [sum(x * w for x, w in zip(margin(row), weights, strict=True)) for row in test]
    challenges = []
    for facts, instructions, chosen, rejected in CHALLENGE:
        row = dict(facts=facts, instructions=instructions, chosen=chosen, rejected=rejected)
        challenges.append(sum(x * w for x, w in zip(margin(row), weights, strict=True)))
    return rows, dict(features=FEATURES, weights=weights, train_pairs=len(rows), test_pairs=len(test),
                      test_preferred=sum(m > 0 for m in margins), test_ties=margins.count(0.),
                      challenge_pairs=len(challenges), challenge_wins=sum(m > 0 for m in challenges),
                      challenge_ties=challenges.count(0.), challenge_margins=challenges,
                      source_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())


def main():
    """Write development artifacts under ignored target, including training rows only."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--plan', type=Path, help='Private compiled-app qualification folder')
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1] / 'target'
    root.mkdir(exist_ok=True)
    rows, report = train()
    folder = Path(tempfile.mkdtemp(dir=root, prefix='search-training-'))
    data = b''.join((json.dumps(row, sort_keys=True) + '\n').encode() for row in rows)
    (folder / 'preferences.jsonl').write_bytes(data)
    report['train_sha256'] = hashlib.sha256(data).hexdigest()
    if args.plan:
        from qualify_search_model import CASES
        directory = args.plan.resolve(strict=True)
        if directory.parent != root or not directory.name.startswith('search-model-'):
            parser.error('Select a local model comparison under target')
        settings = json.loads((directory / 'inputs.private.json').read_bytes())
        raw = (directory / 'result.private.json').read_bytes()
        plan = json.loads(raw)['plan']
        facts, instruction, _, _ = CASES[settings['case']]
        report['result_sha256'] = hashlib.sha256(raw).hexdigest()
        report['order'] = rank(report['weights'], facts, instruction, plan['queries'])
    (folder / 'report.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
    print(folder)
    print(json.dumps(report))


if __name__ == '__main__':
    main()
