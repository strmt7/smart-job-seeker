"""Reviewed Strata identity for isolated model checks. Never copy or provision models here."""
from argparse import Namespace
from dataclasses import asdict, dataclass
import hashlib
import json
import os
from pathlib import Path

from form_corpus import (MUSE_CONTEXT as CONTEXT, MUSE_MODEL as MODEL, SHA, STRATA_PROFILE,
                         strata_assets, strata_rehearsal_digest)

WORKER_GIB = STRATA_PROFILE['ram_budget_gib']
GIB = 2**30
LEGACY_PATHS = ('SJS_STRATA_ENGINE', 'SJS_STRATA_PACK', 'SJS_STRATA_PYTHON', 'SJS_STRATA_VISION_DIR')


@dataclass(frozen=True)
class EntryController:
    """Keep the requested Strata trials fixed across a qualification segment."""

    model_entry_order: bool
    detail_zoom: bool
    grouped_readback: bool = False

    def __post_init__(self) -> None:
        if self.detail_zoom and self.grouped_readback:
            raise ValueError('Compare grouped readback and detail zoom in separate runs')

    @classmethod
    def from_args(cls, args: Namespace) -> 'EntryController':
        """Only the compiled launcher offers grouped readback."""
        return cls(getattr(args, 'model_entry_order', False),
                   getattr(args, 'strata_detail_zoom', False),
                   getattr(args, 'strata_grouped_readback', False))

    def apply_environment(self, environment: dict[str, str]) -> None:
        """Replace inherited trial settings with the requested comparison arm."""
        for key, enabled in (('SJS_STRATA_ENTRY_ORDER', self.model_entry_order),
                             ('SJS_STRATA_DETAIL_ZOOM', self.detail_zoom),
                             ('SJS_STRATA_GROUPED_READBACK', self.grouped_readback)):
            if enabled:
                environment[key] = '1'
            else:
                environment.pop(key, None)


@dataclass(frozen=True)
class MuseStudy:
    """Identities recomputed from independent inputs, never taken from a case receipt."""

    corpus_sha256: str
    bindings_sha256: str
    preflight_sha256: str
    profile_sha256: str

    @classmethod
    def from_preflight(cls, report: dict) -> 'MuseStudy':
        """Bind an entire fictional held-out freeze to the verified Strata settings."""
        intake = report['intake']
        staged = report.get('held_out_preflight', {})
        if (report['schema'] != 3 or report['disjoint'] is not True or intake['development']
                or not intake['held_out'] or staged.get('verified_cases') != intake['held_out']
                or staged.get('meets_declared_minima') is not True):
            raise ValueError('Independent evaluation requires a complete disjoint held-out panel')
        data = json.dumps(report, sort_keys=True, separators=(',', ':')).encode()
        return cls(intake['corpus_sha256'], staged['bindings_sha256'], hashlib.sha256(data).hexdigest(),
                   strata_rehearsal_digest(strata_assets()))

    def stamp(self) -> dict:
        """Record purpose and exact inputs in both the panel manifest and every case."""
        return dict(purpose='offline_muse_held_out', **asdict(self))

    def verify_inputs(self, cases, corpus_digest) -> None:
        """Reject mixed, tuned, public or changed inputs before the first case runs."""
        if (not cases or corpus_digest != self.corpus_sha256
                or any(not SHA.fullmatch(value) for value in asdict(self).values())
                or self.profile_sha256 != strata_rehearsal_digest(strata_assets())
                or any(case['partition'] != 'held_out' or case['source_kind'] != 'fictional'
                       or case['used_for_tuning'] is not False for case in cases.values())):
            raise ValueError('Independent Muse inputs or profile changed')


def qualification_budget(available, reserve, *, client_gib=1):
    """Bound the outer Windows Job. Only a cold engine needs a fresh model allocation."""
    room = (available - reserve) // GIB
    if room < client_gib:
        raise RuntimeError('Insufficient physical RAM for the qualification client and host reserve')
    return min(WORKER_GIB + client_gib, room) * GIB


def installed_directory():
    """Resolve the real registration before a test substitutes private Windows folders."""
    if any(key in os.environ for key in LEGACY_PATHS):
        raise ValueError('Clear Lite engine paths before running Muse qualification')
    selected = os.environ.get('SJS_STRATA_INSTALL')
    local = os.environ.get('LOCALAPPDATA')
    directory = Path(selected) if selected else Path(local or '') / 'Strata/install'
    if not directory.is_absolute() or not directory.is_dir():
        raise ValueError('Select an existing absolute SJS_STRATA_INSTALL directory')
    return str(directory.resolve(strict=True))
