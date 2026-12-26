"""Reviewed Strata identity for isolated model checks. Never copy or provision models here."""
import os
from pathlib import Path

from form_corpus import MUSE_CONTEXT as CONTEXT, MUSE_MODEL as MODEL, STRATA_PROFILE

WORKER_GIB = STRATA_PROFILE['ram_budget_gib']
GIB = 2**30
LEGACY_PATHS = ('SJS_STRATA_ENGINE', 'SJS_STRATA_PACK', 'SJS_STRATA_PYTHON', 'SJS_STRATA_VISION_DIR')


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
