"""Select and verify an owned native model qualification profile."""
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path


ROCM_RECIPE = Path(__file__).with_name('windows-rocm-candidate.json')


@dataclass(frozen=True)
class NativeQualificationProfile:
    environment: dict[str, str]
    expected: dict[str, str]
    recipe_sha256: str | None

    def verify_runtime(self, runtime):
        """Check actual runtime evidence against this selected qualification profile.

        Args:
            runtime: Retained runtime verification receipt.

        Returns:
            None when the required exact profile evidence matches.

        Raises:
            RuntimeError: Required runtime evidence differs.
        """
        if not isinstance(runtime, dict) or any(runtime.get(key) != val for key, val in self.expected.items()):
            raise RuntimeError('The native receipt did not verify the requested runtime profile')
        if 'draft_mode' in self.expected:
            timing = runtime.get('decode_timing')
            drafts = timing.get('drafts') if isinstance(timing, dict) else None
            accepted = drafts.get('accepted') if isinstance(drafts, dict) else None
            proposed = drafts.get('proposed') if isinstance(drafts, dict) else None
            if type(accepted) is not int or type(proposed) is not int or not 0 < accepted <= proposed:
                raise RuntimeError('The native runtime did not verify any accepted draft tokens')

    def recipe_unchanged(self):
        """Check the retained native runtime recipe identity.

        Returns:
            True when no separate recipe is bound or its digest still matches.
        """
        return (self.recipe_sha256 is None
                or hashlib.sha256(ROCM_RECIPE.read_bytes()).hexdigest() == self.recipe_sha256)


def add_profile_arguments(parser):
    """Register the supported explicit native qualification profile options.

    Args:
        parser: Existing qualification argument parser.

    Returns:
        None; extends its profile options.
    """
    profile = parser.add_mutually_exclusive_group()
    profile.add_argument('--rocm-candidate', type=Path, help='Reviewed ROCm assembly directory under target')
    profile.add_argument('--vulkan-device-local', action='store_true',
                         help='Qualify the pinned Vulkan runtime with device-local allocation preferred')
    parser.add_argument('--embedded-mtp', action='store_true',
                        help='Qualify embedded drafting on the reviewed 64K GGUF')


def select_profile(args, parser, target):
    """Select and bind the explicitly reviewed native qualification profile.

    Args:
        args: Parsed qualification arguments.
        parser: Existing parser for invalid selections.
        target: Local target directory for qualification.

    Returns:
        NativeQualificationProfile with expected runtime and optional recipe identity.

    Raises:
        SystemExit: Invalid or unavailable profile inputs.
    """
    environment = {}
    allocator_env = []
    allocator = 'default'
    if args.vulkan_device_local:
        environment['WAYPOINT_TEST_VULKAN_DEVICE_LOCAL'] = '1'
        allocator_env = [['GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM', '1']]
        allocator = 'vulkan_device_local'
    expected = {
        'backend': 'Vulkan',
        'runtime_allocator': allocator,
        'allocator_env_sha256': hashlib.sha256(json.dumps(allocator_env, separators=(',', ':')).encode()).hexdigest(),
    }
    if args.embedded_mtp:
        environment['WAYPOINT_TEST_EMBEDDED_MTP'] = '1'
        expected['draft_mode'] = 'embedded_mtp'
    recipe_sha256 = None
    if args.rocm_candidate:
        try:
            candidate = args.rocm_candidate.resolve(strict=True)
        except OSError:
            parser.error('The requested ROCm assembly directory is unavailable')
        target = target.resolve(strict=True)
        if (candidate == target or not candidate.is_relative_to(target) or not candidate.is_dir()
                or args.rocm_candidate.is_symlink() or args.rocm_candidate.is_junction()):
            parser.error('Select an ordinary ROCm assembly directory under target')
        raw = ROCM_RECIPE.read_bytes()
        recipe = json.loads(raw)
        recipe_sha256 = hashlib.sha256(raw).hexdigest()
        environment['WAYPOINT_TEST_ROCM_CANDIDATE'] = str(candidate)
        expected.update(backend=recipe['backend'], version=recipe['build'], commit=recipe['commit'],
                        device_target=recipe['target'], runtime_inventory_sha256=recipe['runtime_inventory']['sha256'])
    return NativeQualificationProfile(environment, expected, recipe_sha256)
