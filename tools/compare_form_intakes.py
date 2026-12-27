"""Check frozen development and held-out forms for exact overlap without running a browser or model."""

import argparse
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path

from form_corpus import read_corpus, validate_corpus
from qualify_preparation_ui import private_file
from summarize_form_panel import verified_archive


@dataclass(frozen=True)
class Intake:
    """Identify a private corpus by its original digest and optional separate archive directory."""

    corpus: Path
    sha256: str
    archives: Path | None = None


def _read_intake(spec: Intake, root: Path, role: str):
    """Read one pinned corpus with provenance and resolve its private archive root."""
    path = private_file(spec.corpus, root)
    corpus, digest = read_corpus(path)
    if digest != spec.sha256.lower():
        raise ValueError(f'{role} corpus differs from its frozen digest')
    cases, partitions = validate_corpus(corpus)
    if corpus['schema'] != 6 or any('provenance' not in case for case in cases.values()):
        raise ValueError(f'{role} requires schema 6 provenance for every case')
    directory = spec.archives if spec.archives is not None else path.parent
    if directory.is_symlink() or directory.is_junction():
        raise ValueError('Redirected archive directory')
    archives = directory.resolve(strict=True)
    if not archives.is_relative_to(root) or not archives.is_dir():
        raise ValueError('Archive directory outside the private root')
    return cases.values(), archives, dict(corpus_sha256=digest, revision=corpus['revision'], **partitions)


def _declared_documents(case, archive):
    """Find every saved HTML variant for declared controls, ancestor frames and the stop.

    The validated corpus supplies browser URLs and a digest for the terminal view.
    Compare only the verified response inventory. A route created by client script
    may have no independent HTTP response. Count such gaps without guessing a body.
    """
    urls = set()
    for field in case['expected_fields']:
        logical = field['control']['logical']
        urls.add(logical['document_url'])
        urls.update(scope['document_url'] for scope in logical['scopes'] if scope['kind'] == 'frame')
    # Browser fragments are not part of a captured request. Keep the query intact.
    requests = {hashlib.sha256(url.encode()).hexdigest(): hashlib.sha256(url.partition('#')[0].encode()).hexdigest()
                for url in urls}
    terminal = case['workflow']['terminal']['document_url_sha256']
    wanted = set(requests.values())
    wanted.add(requests.get(terminal, terminal))
    matched, bodies = set(), set()
    for (method, url, _), variants in archive.resources.items():
        if method != 'GET':
            continue
        identity = hashlib.sha256(url.encode()).hexdigest()
        if identity not in wanted:
            continue
        for item in variants:
            if (not 200 <= item['status'] < 300 or item.get('request_origin_absent_asset')
                    or item.get('request_origin_absent_stylesheet')):
                continue
            if any(header['name'].lower() == 'content-type' and header['value'].split(';')[0].strip().lower()
                   in ('text/html', 'application/xhtml+xml') for header in item['headers']):
                matched.add(identity)
                bodies.add(item['body_sha256'])
    return bodies - archive.entry_document_sha256s, len(wanted - matched)


def compare_intakes(development: Intake, intake: Intake) -> dict:
    """Compare held-out journeys against both current and historical development inputs.

    Args:
        development: Development-only panel pinned before comparison.
        intake: Separately frozen panel with held-out cases and optional older development cases.

    Returns:
        Aggregate counts and corpus fingerprints. Each overlap count measures affected
        held-out cases, even when multiple variants match. A case may match several checks.

    Raises:
        ValueError: A partition, corpus, provenance record or archive cannot be verified.
        OSError: A required private file is unavailable.
    """
    root = (Path(__file__).resolve().parents[1] / 'target').resolve(strict=True)
    current, current_root, current_info = _read_intake(development, root, 'Development')
    frozen, frozen_root, frozen_info = _read_intake(intake, root, 'Intake')
    if current_info['held_out'] or not frozen_info['held_out']:
        raise ValueError('Expected development-only inputs and a separate nonempty held-out partition')

    identifiers = {key: set() for key in ('case_id', 'family_or_template', 'manifest', 'opening_body')}
    additional = set()
    unresolved = {'development': 0, 'held_out': 0}
    held_out = []
    for cases, directory in ((current, current_root), (frozen, frozen_root)):
        for case in cases:
            captured = directory / case['id'] / 'source-page'
            archive, _, _ = verified_archive(captured, directory, case)
            if not archive.entry_document_sha256s:
                raise ValueError('Cannot establish the opening document identity')
            documents, missing = _declared_documents(case, archive)
            unresolved[case['partition']] += missing
            keys = {
                'case_id': {case['id']},
                'family_or_template': {case['family'], *case['provenance']['template_ancestors']},
                'manifest': {case['input_manifest_sha256']},
                'opening_body': archive.entry_document_sha256s,
            }
            if case['partition'] == 'development':
                additional.update(documents)
                for key, values in keys.items():
                    identifiers[key].update(values)
            else:
                held_out.append((keys, documents))

    overlaps = dict.fromkeys((*identifiers, 'additional_document_body'), 0)
    affected = 0
    all_development = identifiers['opening_body'] | additional
    for case, documents in held_out:
        matches = [key for key, values in identifiers.items() if not values.isdisjoint(case[key])]
        # A form opened directly in one journey may be embedded or appear later in another.
        if not documents.isdisjoint(all_development) or not case['opening_body'].isdisjoint(additional):
            matches.append('additional_document_body')
        for key in matches:
            overlaps[key] += 1
        affected += bool(matches)
    disjoint = affected == 0
    if disjoint and any(unresolved.values()):
        disjoint = None
    return dict(schema=2, development=current_info, intake=frozen_info, overlapping_held_out_cases=affected,
                held_out_cases_by_overlap=overlaps, unresolved_declared_documents=unresolved,
                disjoint=disjoint)


class _PrivateParser(argparse.ArgumentParser):
    """Keep normal help while suppressing argument values in diagnostics."""

    def error(self, message):
        self.exit(2, 'Invalid arguments. Use --help for the expected options.\n')


def main() -> None:
    """Print counts only. Exit 1 for overlap and 2 for incomplete or invalid evidence."""
    parser = _PrivateParser(description=__doc__, allow_abbrev=False)
    for role in ('development', 'intake'):
        parser.add_argument(f'--{role}-corpus', type=Path, required=True)
        parser.add_argument(f'--{role}-sha256', required=True, help='independently recorded frozen corpus digest')
        parser.add_argument(f'--{role}-archives', type=Path, help='case directories, defaulting to the corpus parent')
    args = parser.parse_args()
    try:
        report = compare_intakes(
            Intake(args.development_corpus, args.development_sha256, args.development_archives),
            Intake(args.intake_corpus, args.intake_sha256, args.intake_archives))
    except (OSError, ValueError, TypeError, KeyError, RuntimeError, OverflowError):
        # Parser diagnostics can include private paths and case identifiers.
        parser.exit(2, 'Unable to verify both frozen corpora. Check digests, partitions, provenance and archives.\n')
    print(json.dumps(report, sort_keys=True))
    if report['disjoint'] is None:
        raise SystemExit(2)
    if not report['disjoint']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
