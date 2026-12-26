"""Check frozen development and held-out forms for exact overlap without running a browser or model."""

import argparse
from dataclasses import dataclass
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


def compare_intakes(development: Intake, intake: Intake) -> dict:
    """Compare every held-out opening against both current and historical development inputs.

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
    held_out = []
    for cases, directory in ((current, current_root), (frozen, frozen_root)):
        for case in cases:
            captured = directory / case['id'] / 'source-page'
            archive, _, _ = verified_archive(captured, directory, case)
            if not archive.entry_document_sha256s:
                raise ValueError('Cannot establish the opening document identity')
            keys = {
                'case_id': {case['id']},
                'family_or_template': {case['family'], *case['provenance']['template_ancestors']},
                'manifest': {case['input_manifest_sha256']},
                'opening_body': archive.entry_document_sha256s,
            }
            if case['partition'] == 'development':
                for key, values in keys.items():
                    identifiers[key].update(values)
            else:
                held_out.append(keys)

    overlaps = {key: 0 for key in identifiers}
    affected = 0
    for case in held_out:
        matches = [key for key, values in identifiers.items() if not values.isdisjoint(case[key])]
        for key in matches:
            overlaps[key] += 1
        affected += bool(matches)
    return dict(schema=1, development=current_info, intake=frozen_info, overlapping_held_out_cases=affected,
                held_out_cases_by_overlap=overlaps, disjoint=affected == 0)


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
    if not report['disjoint']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
