"""Verify, collect or independently regrade a frozen offline Muse evaluation."""

import argparse
import json
from pathlib import Path

from compare_form_intakes import Intake, PrivateParser, compare_intakes
from form_corpus import SHA
from muse_profile import MuseStudy, installed_directory
from qualify_preparation_ui import (REPO, frozen_panel_inputs, native_paths, preparation_source_digest,
                                    preparation_source_state, run_panel)
from qualify_rehearsal import AdmissionRefused, QualificationInterrupted
from summarize_form_panel import (form_outcome_gate, publish_panel_summary, release_intake,
                                  summarize, verify_archive_intake)
from verify_grouped_pixels import grouped_pixels_available

INVENTORY = Path(__file__).with_name('muse-development-panels.sha256')


def recorded_panels() -> set[str]:
    """Read the repository's minimum development exposure inventory."""
    panels = set()
    for row in INVENTORY.read_text(encoding='ascii').splitlines():
        digest, _, name = row.partition('  ')
        if not name or not SHA.fullmatch(digest) or digest in panels:
            raise ValueError('Invalid development inventory')
        panels.add(digest)
    if not panels:
        raise ValueError('Missing development inventory')
    return panels


def preflight(intake: Intake, development: list[Intake]) -> tuple[MuseStudy, dict]:
    """Verify all recorded panels and the separately pinned, untouched evaluation.

    Args:
        intake: Independently frozen fictional journeys and their restored files.
        development: Every declared development corpus, including older revisions.

    Returns:
        Independent study identity and aggregate comparison for private reporting.

    Raises:
        ValueError: A panel is missing, unverified, mixed, overlapping or incomplete.
        OSError: A required input is unavailable.
    """
    panels = sorted(development, key=lambda spec: spec.sha256.lower())
    if not recorded_panels().issubset(spec.sha256.lower() for spec in panels):
        raise ValueError('Incomplete development inventory')
    report = compare_intakes(panels[0], intake, additional_development=tuple(panels[1:]),
                             preflight_held_out=True)
    study = MuseStudy.from_preflight(report)
    _, _, cases, digest = frozen_panel_inputs(intake.archives or intake.corpus.parent, intake.corpus)
    study.verify_inputs(cases, digest)
    return study, report


def verify_study_sources(summary):
    """Verify all received cases against the reviewed checkout. A missing run has no build."""
    if 'compiled_identity' not in summary:
        if summary['counts']['missing_receipts'] != summary['counts']['planned']:
            raise ValueError('Missing evaluation source identity')
        return
    source, qualifier = preparation_source_state()
    identity = summary['compiled_identity']
    if (identity['source_sha256'] != preparation_source_digest(source)
            or identity['qualifier_sha256'] != preparation_source_digest(qualifier)):
        raise ValueError('Regrade with the original build inputs and evaluation tools')


def regrade(intake, study, report, directories, output):
    """Rebuild the complete denominator and outcome checks from the private segments."""
    if MuseStudy.from_preflight(report) != study or intake.sha256.lower() != study.corpus_sha256:
        raise ValueError('Preflight and independent evaluation identity disagree')
    root = (REPO / 'target').resolve(strict=True)
    destination = output.resolve()
    if not destination.is_relative_to(root) or output.is_symlink() or output.is_junction():
        raise ValueError('Keep panel results under target')
    archives = verify_archive_intake(intake.corpus, intake.archives or intake.corpus.parent, root)
    summary = summarize(intake.corpus, [], 'held_out', root, compiled=True,
                        receipt_directories=directories, study=study)
    verify_study_sources(summary)
    summary['preflight'] = report
    summary['archive_intake'] = archives
    summary['release_intake'] = release_intake(summary, archives)
    summary['form_outcome_gate'] = form_outcome_gate(summary, summary['release_intake'])
    publish_panel_summary(destination, summary)
    return summary


def main():
    """Require the same independent preflight for launch, continuation and grading."""
    parser = PrivateParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--corpus', type=Path, required=True)
    parser.add_argument('--sha256', required=True, help='independently recorded held-out corpus SHA-256')
    parser.add_argument('--archives', type=Path, help='restored inputs, defaults to corpus parent')
    parser.add_argument('--development', nargs=2, action='append', required=True, metavar=('PATH', 'SHA256'),
                        help='repeat for every recorded development corpus beside its archive directories')
    modes = parser.add_subparsers(dest='mode', required=True)
    modes.add_parser('preflight', allow_abbrev=False)
    run = modes.add_parser('run', allow_abbrev=False)
    for key in ('package', 'node', 'playwright'):
        run.add_argument('--' + key, type=Path, required=True)
    run.add_argument('--after-receipt', type=Path)
    run.add_argument('--max-cases', type=int)
    grade = modes.add_parser('grade', allow_abbrev=False)
    grade.add_argument('--segment', type=Path, action='append', required=True, help='repeat in execution order')
    grade.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    intake = Intake(args.corpus, args.sha256, args.archives or args.corpus.parent)
    stage = 'development inventory, overlap, coverage and frozen inputs'
    try:
        study, report = preflight(intake, [Intake(Path(path), digest) for path, digest in args.development])
        if args.mode == 'preflight':
            print(json.dumps(dict(study=study.stamp(), report=report), sort_keys=True))
        elif args.mode == 'run':
            stage = 'installed runtime, segment continuity and retained qualification receipts'
            if not grouped_pixels_available():
                parser.exit(2, 'Independent grading requires Pillow==13.0.0.\n')
            installed_directory()
            selection = argparse.Namespace(corpus=intake.corpus, run_panel=intake.archives,
                                          partition='held_out', strata=True, after_case=None,
                                          after_receipt=args.after_receipt, max_cases=args.max_cases)
            if not run_panel(selection, *native_paths(args), None, study=study):
                parser.exit(1, 'Unqualified outcomes retained. Regrade all segments together.\n')
        else:
            stage = 'ordered segments, retained evidence and private output path'
            summary = regrade(intake, study, report, args.segment, args.output)
            passed = summary['form_outcome_gate']['meets_measured_thresholds']
            print(json.dumps(dict(counts=summary['counts'], meets_measured_thresholds=passed)))
            if not passed:
                parser.exit(1, 'Measured thresholds unmet. The private report includes missing cases.\n')
    except AdmissionRefused:
        parser.exit(1, 'Insufficient host resources. Check the retained refusal.\n')
    except QualificationInterrupted as stop:
        parser.exit(130 if stop.details['reason'] == 'operator_interrupt' else 1,
                    'Interrupted. Verify worker teardown before resuming.\n')
    except (OSError, ValueError, TypeError, KeyError, RuntimeError, OverflowError, AttributeError, IndexError):
        parser.exit(2, f'Unable to verify {stage}.\n')


if __name__ == '__main__':
    main()
