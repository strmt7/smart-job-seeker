"""Reviewed Strata identity for isolated model checks. Never copy or provision models here."""
import os
from pathlib import Path

from form_corpus import MUSE_CONTEXT as CONTEXT, MUSE_MODEL as MODEL

WORKER_GIB = 22
LEGACY_PATHS = ('SJS_STRATA_ENGINE', 'SJS_STRATA_PACK', 'SJS_STRATA_PYTHON', 'SJS_STRATA_VISION_DIR')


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
