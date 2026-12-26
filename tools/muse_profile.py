"""Reviewed Strata identity for isolated model checks. Never copy or provision models here."""
from argparse import Namespace
from dataclasses import dataclass
import os
from pathlib import Path

from form_corpus import MUSE_CONTEXT as CONTEXT, MUSE_MODEL as MODEL, STRATA_PROFILE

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
