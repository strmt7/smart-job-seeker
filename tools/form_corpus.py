"""Source-bound metadata and conservative accounting for existing form qualifiers.

This module never runs browsers/models, supplies answers or fetches source pages.
Real source manifests and corpus files stay in ignored/private qualification data.
"""
from datetime import date
from pathlib import Path
import base64
import hashlib
import json
import math
import re

if __package__:
    from .verify_grouped_pixels import grouped_png_size, verify_compact_pixels, verify_grouped_pixels, verify_summary_pixels
else:
    from verify_grouped_pixels import grouped_png_size, verify_compact_pixels, verify_grouped_pixels, verify_summary_pixels

MAX_BYTES = 1024 * 1024
MAX_CANDIDATE_BYTES = 96 * 1024
GROUPED_LAYOUT = 'matched_text_pixels_1x'
ID = re.compile(r"[a-z0-9][a-z0-9_.-]{0,95}\Z")
SHA = re.compile(r"[0-9a-f]{64}\Z")
LOCALE = re.compile(r"[a-z]{2,3}(?:-[a-zA-Z0-9]{2,8}){0,3}\Z")


def sha(path):
    """Hash an exact existing input file.

    Args:
        path: Input path.

    Returns:
        SHA-256 hex digest.

    Raises:
        OSError: File cannot be read.
    """
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def candidate_snapshot_sha(path):
    """Hash the bounded ordinary frozen candidate snapshot.

    Args:
        path: Frozen candidate snapshot file.

    Returns:
        SHA-256 of the exact bytes.

    Raises:
        ValueError: File type or snapshot size is invalid.
    """
    path = Path(path)
    if not path.is_file() or path.is_symlink() or path.is_junction():
        raise ValueError('Expected an ordinary saved candidate snapshot')
    with path.open('rb') as stream:
        raw = stream.read(MAX_CANDIDATE_BYTES + 1)
    if not 0 < len(raw) <= MAX_CANDIDATE_BYTES:
        raise ValueError('Saved candidate snapshot exceeds its size limit or is empty')
    return hashlib.sha256(raw).hexdigest()


def bounded_value(value):
    """Check whether a retained form value fits the evaluator text bounds.

    Args:
        value: Observed or expected form value.

    Returns:
        True for a bounded valid text value.
    """
    return (isinstance(value, str) and len(value) <= 4000 and len(value.encode('utf-8')) <= 16000
            and not any(ord(c) < 32 and c not in '\r\n\t' or ord(c) == 127 for c in value))


def canonical_iso_date(value):
    """Check a date against its canonical ISO representation.

    Args:
        value: Date string.

    Returns:
        True when parsing and canonical serialization agree.
    """
    try:
        return date.fromisoformat(value).isoformat() == value
    except ValueError:
        return False


PHONE_COMPARISON = 'international_telephone_presentation'


def canonical_international_telephone(value):
    # Independent evaluator implementation; no browser/model normalizer is reused.
    """Normalize an admitted international telephone presentation independently of the product normalizer.

    Args:
        value: Expected or observed telephone text.

    Returns:
        Canonical plus-prefixed digits or None for invalid presentation.
    """
    if not isinstance(value, str) or not 2 <= len(value) <= 128 or not value.startswith('+'):
        return None
    digits, group_start = [], None
    for char in value[1:]:
        if char in '0123456789':
            if not digits and char == '0' or len(digits) == 15:
                return None
            digits.append(char)
        elif char in ' -.' and digits:
            pass
        elif char == '(' and digits and group_start is None:
            group_start = len(digits)
        elif char == ')' and group_start is not None and len(digits) > group_start:
            group_start = None
        else:
            return None
    if not digits or group_start is not None or value[-1] not in '0123456789)':
        return None
    return '+' + ''.join(digits)


def expected_value_matches(field, row):
    """Compare independently declared field truth with retained native value or attachment evidence.

    Args:
        field: Frozen expected field descriptor.
        row: Observed native entry.

    Returns:
        True only when the expected comparison and required retained evidence match.
    """
    if field['kind'] == 'file':
        return isinstance(row.get('attachment'), dict) and row['attachment'].get('sha256') == field['expected']['sha256']
    actual = row.get('native_value')
    if not bounded_value(actual):
        return False
    expected = field['expected']
    if 'option_value' in expected:
        choice = row.get('native_choice')
        if (not isinstance(choice, dict) or choice.get('label') != actual
                or type(choice.get('index')) is not int or not 0 <= choice['index'] < 1000
                or choice.get('value') != expected['option_value']):
            return False
    if 'comparison' not in expected:
        return actual == expected['value']
    actual_key = canonical_international_telephone(actual)
    intended = row.get('intended_value')
    mode = row.get('value_comparison')
    proof = (mode == 'exact' and actual == intended or mode == PHONE_COMPARISON
             and actual_key is not None and actual_key == canonical_international_telephone(intended))
    return proof and actual_key is not None and actual_key == canonical_international_telephone(expected['value'])


def section_key(sections):
    """Validate and canonicalize an ordered native section path.

    Args:
        sections: Section caption sequence.

    Returns:
        Tuple of ordered section captions.

    Raises:
        ValueError: Section identity is invalid.
    """
    if (not isinstance(sections, list) or len(sections) > 16
            or any(not isinstance(x, str) or not 1 <= len(x) <= 400 or any(ord(c) < 32 for c in x) for x in sections)):
        raise ValueError('Invalid native section path')
    return tuple(sections)


def logical_key(logical):
    """Validate and canonicalize the complete structural control identity.

    Args:
        logical: Recorded logical identity and nested scopes.

    Returns:
        Tuple including schema kind, document, selector and scope chain.

    Raises:
        ValueError: Logical identity or scope is invalid.
    """
    def text(value, limit):
        return (isinstance(value, str) and 1 <= len(value) <= limit
                and not any(ord(c) < 32 or ord(c) == 127 for c in value))
    if (not isinstance(logical, dict) or set(logical) != {'schema', 'document_url', 'selector', 'scopes'}
            or type(logical['schema']) is not int or logical['schema'] != 1
            or not text(logical['document_url'], 8192) or not text(logical['selector'], 4096)
            or not isinstance(logical['scopes'], list) or len(logical['scopes']) > 8
            or len(json.dumps(logical, ensure_ascii=False, separators=(',', ':')).encode('utf-8')) > 32768):
        raise ValueError('Missing or invalid structural control identity')
    scopes = []
    for scope in logical['scopes']:
        if not isinstance(scope, dict) or scope.get('kind') not in ['frame', 'shadow']:
            raise ValueError('Invalid structural control scope')
        frame = scope['kind'] == 'frame'
        if (set(scope) != {'kind', 'owner_selector'} | ({'document_url'} if frame else set())
                or not text(scope['owner_selector'], 4096)
                or frame and not text(scope['document_url'], 8192)):
            raise ValueError('Invalid structural control scope')
        scopes.append((scope['kind'], scope['owner_selector'], scope.get('document_url')))
    return 'logical-v1', logical['document_url'], logical['selector'], tuple(scopes)


def control_key(control, version=2):
    """Canonicalize the control identity using the frozen corpus schema.

    Args:
        control: Expected or observed control identity.
        version: Corpus schema version.

    Returns:
        Origin, selector or logical identity, and section path tuple.

    Raises:
        ValueError: Required control identity fields are invalid.
    """
    required = {'origin', 'sections'} | ({'logical'} if version >= 3 else {'selector'})
    if (not isinstance(control, dict) or not required <= set(control)
            or not set(control) <= {'origin', 'selector', 'sections', 'logical', 'logical_error'}
            or not isinstance(control['origin'], str) or not 1 <= len(control['origin']) <= 512
            or any(ord(c) < 32 or ord(c) == 127 for c in control['origin'])
            or 'selector' in control and (not isinstance(control['selector'], str)
                or not 1 <= len(control['selector']) <= 4096
                or any(ord(c) < 32 or ord(c) == 127 for c in control['selector']))
            or 'logical_error' in control and (not isinstance(control['logical_error'], str)
                or not 1 <= len(control['logical_error']) <= 2048)
            or 'logical' in control and 'logical_error' in control):
        raise ValueError('Missing native control identity')
    logical = logical_key(control['logical']) if 'logical' in control else None
    selector = logical if version >= 3 else control['selector']
    return control['origin'], selector, section_key(control['sections'])


def summary_key(key):
    """Canonicalize the independent final-review row identity.

    Args:
        key: Final row section path and label.

    Returns:
        Section-path and label tuple.

    Raises:
        ValueError: Row identity is invalid.
    """
    if (not isinstance(key, dict) or set(key) != {'label', 'sections'}
            or not bounded_value(key['label']) or not key['label'].strip()):
        raise ValueError('Invalid final review row identity')
    return section_key(key['sections']), key['label']


def validate_journey(workflow, fields):
    """Validate independent expected section membership and terminal truth.

    Args:
        workflow: Frozen ordered workflow and terminal expectation.
        fields: Expected control descriptors.

    Returns:
        None when the declared journey is structurally valid.

    Raises:
        ValueError: Section, conditional or terminal truth is inconsistent.
    """
    base = {'sections', 'terminal'}
    if not isinstance(workflow, dict) or set(workflow) not in (base, base | {'conditional_steps'}):
        raise ValueError('Invalid saved journey truth')
    sections = workflow['sections']
    if (not isinstance(sections, list) or not 1 <= len(sections) <= 32
            or any(not isinstance(section, list) or len(section) > 128
                   or any(not isinstance(field, str) for field in section) for section in sections)):
        raise ValueError('Invalid ordered section truth')
    assigned = [field for section in sections for field in section]
    if sorted(assigned) != sorted(field['id'] for field in fields):
        raise ValueError('Every expected control needs one declared section')
    if 'conditional_steps' in workflow:
        validate_conditional_steps(workflow['conditional_steps'], sections, fields)
    terminal = workflow['terminal']
    base = {'kind', 'reason', 'document_url_sha256'}
    if (not isinstance(terminal, dict) or not isinstance(terminal.get('reason'), str)
            or not ID.fullmatch(terminal['reason'])
            or not isinstance(terminal.get('document_url_sha256'), str)
            or not SHA.fullmatch(terminal['document_url_sha256'])):
        raise ValueError('Invalid expected terminal state')
    if terminal.get('kind') == 'manual_review' and set(terminal) == base | {'barriers'}:
        barriers = terminal['barriers']
        if (not isinstance(barriers, list) or len(barriers) > 8
                or any(not bounded_value(wall) or not 1 <= len(wall) <= 160 for wall in barriers)
                or len(set(barriers)) != len(barriers)):
            raise ValueError('Invalid expected manual-review barriers')
        return
    if terminal.get('kind') != 'final_review' or set(terminal) != base | {'rows'}:
        raise ValueError('Invalid expected terminal state')
    rows = terminal['rows']
    if not isinstance(rows, list) or not 1 <= len(rows) <= 128:
        raise ValueError('Invalid final review rows')
    keys, row_fields = set(), []
    for row in rows:
        if (not isinstance(row, dict) or set(row) != {'field', 'key', 'value'}
                or not isinstance(row['field'], str) or not bounded_value(row['value'])):
            raise ValueError('Invalid final review row')
        key = summary_key(row['key'])
        if key in keys:
            raise ValueError('Ambiguous final review row')
        keys.add(key)
        row_fields.append(row['field'])
    if sorted(row_fields) != sorted(field['id'] for field in fields if field['answerability'] == 'answerable'):
        raise ValueError('Final review rows must cover each answerable control once')


def validate_conditional_steps(steps, sections, fields):
    """Validate the frozen conditional control inventories and trigger sequence.

    Args:
        steps: Expected before/after conditional observations.
        sections: Ordered section membership.
        fields: Frozen expected field descriptors.

    Returns:
        None when every conditional step is consistent with its section truth.

    Raises:
        ValueError: Invalid trigger, membership or unchanged inventory.
    """
    if not isinstance(steps, list) or len(steps) > 128:
        raise ValueError('Invalid conditional view sequence')
    answerable = {field['id'] for field in fields if field['answerability'] == 'answerable'}
    previous_section = 1
    for step in steps:
        base = {'section', 'trigger', 'before', 'after'}
        if not isinstance(step, dict) or set(step) not in (base, base | {'catalog_update'}):
            raise ValueError('Invalid conditional step truth')
        section, trigger = step['section'], step['trigger']
        if (type(section) is not int or not previous_section <= section <= len(sections)
                or not isinstance(trigger, str) or trigger not in answerable):
            raise ValueError('Invalid conditional section or trigger')
        previous_section = section
        members = set(sections[section - 1])
        for inventory in (step['before'], step['after']):
            if (not isinstance(inventory, list) or len(inventory) > 128
                    or any(not isinstance(field, str) or field not in members for field in inventory)
                    or len(set(inventory)) != len(inventory) or trigger not in inventory):
                raise ValueError('Invalid conditional control inventory')
        if 'catalog_update' in step:
            change = step['catalog_update']
            if (not isinstance(change, dict) or set(change) != {'field', 'before', 'after'}
                    or step['before'] != step['after'] or change['field'] not in step['before']
                    or change['field'] == trigger or change['field'] not in answerable):
                raise ValueError('Invalid conditional catalog identity')
            field = next(field for field in fields if field['id'] == change['field'])
            for choices in (change['before'], change['after']):
                if (not isinstance(choices, list) or len(choices) > 1000
                        or any(not bounded_value(choice) or not choice.strip() for choice in choices)
                        or len(set(choices)) != len(choices)):
                    raise ValueError('Invalid conditional option labels')
            if (field['kind'] != 'select' or 'option_value' not in field['expected']
                    or field['expected']['value'] in change['before']
                    or field['expected']['value'] not in change['after']):
                raise ValueError('Conditional catalog must introduce the expected choice')
        elif set(step['before']) == set(step['after']):
            raise ValueError('Conditional inventory must change')


def read_corpus(path):
    """Read the bounded frozen corpus without accepting duplicate JSON keys.

    Args:
        path: Corpus metadata file.

    Returns:
        Parsed corpus and SHA-256 of exact source bytes.

    Raises:
        ValueError: Corpus metadata exceeds its budget or is ambiguous.
    """
    with Path(path).open('rb') as stream:
        raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError('Corpus exceeds the 1 MiB metadata budget')
    def unique_pairs(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError('Duplicate corpus JSON key')
            result[key] = value
        return result
    corpus = json.loads(raw, object_pairs_hook=unique_pairs)
    return corpus, hashlib.sha256(raw).hexdigest()


def validate_provenance(value):
    """Validate frozen case provenance and template ancestry.

    Args:
        value: Case provenance record.

    Returns:
        None when the declared provenance shape is valid.

    Raises:
        ValueError: Invalid provenance, date or ancestry.
    """
    keys = {'case_revision', 'locale', 'template_ancestors', 'source_permission',
            'fixture_kind', 'route_class', 'frozen_on'}
    if (not isinstance(value, dict) or set(value) != keys
            or type(value['case_revision']) is not int or value['case_revision'] < 1
            or not isinstance(value['locale'], str) or not LOCALE.fullmatch(value['locale'])
            or any(not isinstance(value[key], str) or not ID.fullmatch(value[key])
                   for key in ('source_permission', 'fixture_kind', 'route_class'))
            or not isinstance(value['frozen_on'], str) or len(value['frozen_on']) != 10):
        raise ValueError('Invalid frozen case provenance')
    if not canonical_iso_date(value['frozen_on']):
        raise ValueError('Invalid frozen case date')
    ancestors = value['template_ancestors']
    if (not isinstance(ancestors, list) or not 1 <= len(ancestors) <= 16
            or any(not isinstance(item, str) or not ID.fullmatch(item) for item in ancestors)
            or len(set(ancestors)) != len(ancestors)):
        raise ValueError('Missing or ambiguous template ancestry')


def validate_corpus(corpus):
    """Validate frozen corpus identity, partitions and independent expected field/workflow truth.

    Args:
        corpus: Parsed frozen corpus.

    Returns:
        Case-by-ID mapping and partition counts.

    Raises:
        ValueError: Inconsistent identity, partition, fields or workflow truth.
    """
    if (not isinstance(corpus, dict) or set(corpus) != {'schema', 'corpus_id', 'revision', 'cases'}
            or corpus['schema'] not in [1, 2, 3, 4, 5, 6] or type(corpus['schema']) is not int
            or not isinstance(corpus['corpus_id'], str) or not ID.fullmatch(corpus['corpus_id'])
            or type(corpus['revision']) is not int or corpus['revision'] < 1
            or not isinstance(corpus['cases'], list) or not 1 <= len(corpus['cases']) <= 256):
        raise ValueError('Invalid corpus identity or case budget')
    version = corpus['schema']
    identity_keys = {'input_manifest_sha256', 'profile_sha256'}
    if version == 6:
        identity_keys.add('candidate_snapshot_sha256')
    case_keys = {'id', 'family', 'partition', 'source_kind', 'used_for_tuning',
                 'coverage_scope', 'expected_fields'} | identity_keys
    if version >= 2:
        case_keys.add('workflow')
    provenance = version == 6 and any(isinstance(case, dict) and 'provenance' in case for case in corpus['cases'])
    if provenance:
        case_keys.add('provenance')
    by_id, families, inputs = {}, {}, {}
    templates = {}
    partitions = {'development': 0, 'held_out': 0}
    for case in corpus['cases']:
        if not isinstance(case, dict) or set(case) != case_keys:
            raise ValueError('Invalid case metadata')
        if any(not isinstance(case[key], str) or not ID.fullmatch(case[key]) for key in ['id', 'family']):
            raise ValueError('Invalid case/family identity')
        if case['id'] in by_id:
            raise ValueError('Duplicate case identity')
        partition = case['partition']
        if partition not in ['development', 'held_out'] or case['source_kind'] not in ['fictional', 'saved_public']:
            raise ValueError('Invalid partition or source kind')
        if type(case['used_for_tuning']) is not bool or partition == 'held_out' and case['used_for_tuning']:
            raise ValueError('Tuned cases cannot be held out')
        for key in identity_keys:
            if not isinstance(case[key], str) or not SHA.fullmatch(case[key]):
                raise ValueError('Missing exact input identity')
        for registry, key in [(families, case['family']), (inputs, case['input_manifest_sha256'])]:
            if key in registry and registry[key] != partition:
                raise ValueError('Development/held-out input or family leakage')
            registry[key] = partition
        if provenance:
            validate_provenance(case['provenance'])
            for ancestor in case['provenance']['template_ancestors']:
                if templates.setdefault(ancestor, partition) != partition:
                    raise ValueError('Development/held-out template ancestry leakage')
        if case['coverage_scope'] not in ['initial_native_snapshot', 'declared_form']:
            raise ValueError('Missing explicit coverage scope')
        fields = case['expected_fields']
        minimum_fields = 0 if version >= 5 else 1
        if not isinstance(fields, list) or not minimum_fields <= len(fields) <= 128:
            raise ValueError('Invalid expected field denominator')
        field_ids, controls = set(), set()
        kinds = ['text', 'select', 'radio', 'file']
        if version >= 4:
            kinds.append('number')
        if version >= 5:
            kinds.extend(('month', 'unsupported'))
        if version >= 6:
            kinds.append('date')
        for field in fields:
            if (not isinstance(field, dict) or set(field) != {'id', 'label', 'kind', 'answerability'} | ({'control', 'expected', 'required'} if version >= 2 else set())
                    or not isinstance(field['id'], str) or not ID.fullmatch(field['id']) or field['id'] in field_ids
                    or not isinstance(field['label'], str) or not 1 <= len(field['label']) <= 300
                    or any(ord(c) < 32 for c in field['label'])
                    or field['kind'] not in kinds
                    or field['kind'] == 'unsupported' and field['answerability'] != 'unknown'
                    or field['answerability'] not in ['answerable', 'unknown']):
                raise ValueError('Invalid or duplicate expected field')
            field_ids.add(field['id'])
            if version >= 2:
                control = control_key(field['control'], version)
                if control in controls or type(field['required']) is not bool:
                    raise ValueError('Ambiguous control or required flag')
                controls.add(control)
                expected = field['expected']
                if field['answerability'] == 'unknown':
                    if expected is not None:
                        raise ValueError('Unknown answers cannot contain expected values')
                elif (not isinstance(expected, dict)
                      or field['kind'] == 'file' and (set(expected) != {'sha256'} or not isinstance(expected['sha256'], str) or not SHA.fullmatch(expected['sha256']))
                      or field['kind'] != 'file' and (set(expected) not in [{'value'}, {'value', 'comparison'}, {'value', 'option_value'}] or not bounded_value(expected['value']))
                      or 'option_value' in expected and (version < 6 or field['kind'] != 'select'
                          or not bounded_value(expected['option_value']) or not expected['option_value'])
                      or 'comparison' in expected and (field['kind'] != 'text' or expected['comparison'] != PHONE_COMPARISON
                          or canonical_international_telephone(expected['value']) is None)):
                    raise ValueError('Missing independent expected value')
                elif field['kind'] == 'date' and not canonical_iso_date(expected['value']):
                    raise ValueError('Expected a canonical ISO calendar date')
        if version >= 5:
            if case['coverage_scope'] != 'declared_form':
                raise ValueError('Whole-journey schemas require declared form truth')
            validate_journey(case['workflow'], fields)
        elif version >= 2 and case['workflow'] is not None:
            workflow = case['workflow']
            if (case['coverage_scope'] != 'declared_form' or not isinstance(workflow, dict)
                    or set(workflow) != {'final_review', 'required_sections'}
                    or not isinstance(workflow['required_sections'], list) or len(workflow['required_sections']) > 32):
                raise ValueError('Invalid whole-workflow truth')
            control_key(workflow['final_review'], version)
            for section in workflow['required_sections']:
                section_key(section)
        by_id[case['id']] = case
        partitions[partition] += 1
    return by_id, partitions


def bind_case(path, case_id, input_manifest, profile, *, candidate_snapshot=None):
    """Bind one requested case to exact frozen input and candidate/profile identities.

    Args:
        path: Corpus metadata file.
        case_id: Frozen case identifier.
        input_manifest: Exact recorded input manifest path.
        profile: Original profile path for legacy corpus versions.
        candidate_snapshot: Required frozen candidate snapshot for schema 6.

    Returns:
        Bound corpus/case identity, digest and partition counts.

    Raises:
        ValueError: Case, schema or input binding does not match.
    """
    corpus, corpus_digest = read_corpus(path)
    cases, partitions = validate_corpus(corpus)
    version = corpus['schema']
    if (candidate_snapshot is not None) != (version == 6):
        raise ValueError('Schema 6 requires a frozen candidate snapshot; earlier schemas use the original profile')
    if case_id not in cases:
        raise ValueError('Case is not in the frozen corpus')
    selected = cases[case_id]
    if sha(input_manifest) != selected['input_manifest_sha256']:
        raise ValueError('Case input/profile identity changed')
    if version == 6:
        if candidate_snapshot_sha(candidate_snapshot) != selected['candidate_snapshot_sha256']:
            raise ValueError('Frozen candidate snapshot identity changed')
    elif sha(profile) != selected['profile_sha256']:
        raise ValueError('Case input/profile identity changed')
    return {'schema': version, 'corpus_id': corpus['corpus_id'], 'revision': corpus['revision'],
            'corpus_sha256': corpus_digest, 'case': selected, 'partition_counts': partitions}


def model_evidence(admission):
    """Bind an active qualification report to the owned native runtime."""
    if not isinstance(admission, dict):
        raise ValueError('Missing actual model evidence')
    if admission.get('engine') != 'llama.cpp':
        raise ValueError('Saved rehearsal scoring requires llama.cpp evidence')
    digest = admission.get('weights_sha256')
    context = admission.get('context_tokens')
    if not isinstance(digest, str) or not SHA.fullmatch(digest) or type(context) is not int or context <= 0:
        raise ValueError('Missing actual model digest or context evidence')
    projector = admission.get('projector_sha256')
    profile = admission.get('profile_sha256')
    effort = admission.get('reasoning_effort')
    completions = admission.get('verified_completions')
    if (any(not isinstance(value, str) or not SHA.fullmatch(value) for value in (projector, profile))
            or not isinstance(effort, str) or not re.fullmatch(r'[a-z][a-z0-9-]{0,23}', effort)
            or effort in {'off', 'none', 'default'}
            or type(completions) is not int or completions < 0 or admission.get('mode') != 'private'
            or admission.get('stopped') is not True or admission.get('session_closed') is not True):
        raise ValueError('Missing verified llama.cpp profile or lifecycle evidence')
    evidence = {'model_digest': digest, 'context_length': context, 'model_engine': 'llama.cpp',
                'projector_digest': projector, 'runtime_profile_digest': profile,
                'reasoning_effort': effort, 'verified_completions': completions}
    fingerprints = ('runtime_inventory_sha256', 'launch_args_sha256')
    if any(key in admission for key in fingerprints):
        launch = {key: admission.get(key) for key in fingerprints}
        if not all(isinstance(value, str) and SHA.fullmatch(value) for value in launch.values()):
            raise ValueError('Invalid llama.cpp bundle or launch evidence')
        evidence.update(launch)
    if 'load_mode' in admission:
        if admission['load_mode'] not in ('auto', 'none'):
            raise ValueError('Invalid reported llama.cpp loading mode')
        evidence['model_load_mode'] = admission['load_mode']
    return evidence


# Independent pins for the development grader. Never import or execute the worker here.
MUSE_MODEL = 'Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS'
MUSE_CONTEXT = 262_144
STRATA_PROFILE = {
    'engine': 'Strata', 'version': '0.1.97', 'control_version': '0.1.97', 'backend': 'HIP',
    'vision_device': 'cpu', 'model': MUSE_MODEL, 'context_tokens': MUSE_CONTEXT,
    'sampling': {'temperature': 1, 'top_p': 0.95, 'top_k': 64}, 'settings_source': 'strata',
    'draft_k': 15, 'reasoning_effort': 'xhigh', 'reasoning_present': True,
    'kv': 'q8_0', 'invalid_completions': 0, 'mode': 'private', 'admission_limit': 3,
    'session_closed': True, 'stopped': True, 'ram_budget_gib': 22,
}


def strata_assets():
    """Independently pinned Muse assets for grading. Earlier Lite hashes remain archived."""
    names = {
        'strata-glimmer.exe': 'engine_sha256',
        'Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS.gguf': 'weights_sha256',
        'dflash-Muse-Glimmer-1.5-30B-Q4_K.gguf': 'draft_sha256',
        'tokenizer/tokenizer.json': 'tokenizer_sha256',
        'tokenizer/chat_template.jinja': 'template_sha256',
        'mmproj-Muse-Glimmer-1.5-30B-Q8_0.gguf': 'vision_sha256',
    }
    hashes = {}
    manifest = Path(__file__).with_name('muse-rehearsal.sha256')
    for line in manifest.read_text(encoding='ascii').splitlines():
        digest, _, name = line.partition('  ')
        if name not in names or not SHA.fullmatch(digest):
            raise ValueError('Invalid Muse checksum entry')
        hashes[names.pop(name)] = digest
    if names:
        raise ValueError('Incomplete Muse checksum manifest')
    return hashes


def rehearsal_sampling(seed):
    """Derive the expected sampler from the trial request independently of the worker."""
    if seed is None:
        return STRATA_PROFILE['sampling']
    if type(seed) is not int or not 1 <= seed < 2**32:
        raise ValueError('Invalid Strata rehearsal seed')
    return dict(temperature=1, top_k=20, top_p=0.95, min_p=0, penalty_repeat=1, penalty_present=0, seed=seed)


def strata_rehearsal_digest(assets, seed=None):
    """Reconstruct the Rust profile using the exact worker bytes in this checkout."""
    worker = Path(__file__).resolve().parents[1] / 'apps/web_app/src/strata_runtime.py'
    identity = {'worker': sha(worker), 'task': 'rehearsal', 'sampling': rehearsal_sampling(seed),
                'schema_header': 'Return exactly one JSON object conforming to this JSON Schema. '
                                 'Preserve the property names and enum values exactly.'}
    identity.update(ple=None, control=sha(worker.with_name('installed_strata.py')))
    for key in ('context_tokens', 'reasoning_effort', 'draft_k', 'kv', 'settings_source'):
        identity[key] = STRATA_PROFILE[key]
    for key in ('engine', 'weights', 'draft', 'template', 'tokenizer', 'vision'):
        identity['model' if key == 'weights' else key] = assets[key + '_sha256']
    return hashlib.sha256(json.dumps(identity, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def check_image_recovery(frame):
    """Validate a discarded greedy length stop independently of the credited answer."""
    row = frame['recovery']
    prompt = frame['usage']['prompt_tokens']
    limit = min(8192, MUSE_CONTEXT - prompt - (1024 - frame['image_tokens']))
    expected = {key: frame[key] for key in ('sequence', 'image_tokens', 'png_sha256', 'rendered_sha256')}
    expected.update(prompt_tokens=prompt, tokens=limit, retry_sampling=rehearsal_sampling(137))
    if (not isinstance(row, dict) or set(row) != set(expected) | {'repeated_tail', 'period', 'prefill_ms', 'elapsed_ms'}
            or json.dumps({k: row[k] for k in expected}, sort_keys=True) != json.dumps(expected, sort_keys=True)
            or any(type(row[k]) not in (int, float) or not 0 < row[k] < math.inf for k in ('prefill_ms', 'elapsed_ms'))
            or type(row['repeated_tail']) is not int or not limit // 2 < row['repeated_tail'] <= limit
            or type(row['period']) is not int or not 1 <= row['period'] <= row['repeated_tail'] // 3):
        raise ValueError('Invalid discarded image generation')


def strata_frames(admission):
    """Reconcile generation order, token budgets and totals and count actual image reads."""
    frames, timing = admission.get('frames'), admission.get('decode_timing')
    if (not isinstance(frames, list) or not frames or not isinstance(timing, dict)
            or not exact_count(admission.get('verified_completions'), len(frames))):
        raise ValueError('Missing Strata generations')
    images = {}
    recoveries = []
    prompts = outputs = thinking = image_tokens = 0
    for index, frame in enumerate(frames, 1):
        if (not isinstance(frame, dict) or not exact_count(frame.get('sequence'), index)
                or not isinstance(frame.get('usage'), dict)):
            raise ValueError('Invalid Strata frame order or usage')
        usage = frame['usage']
        prompt, output = usage.get('prompt_tokens'), usage.get('completion_tokens')
        reasoning = frame.get('reasoning_tokens')
        image = frame.get('image_tokens', 0)
        if 'task' in frame:
            if (not isinstance(frame['task'], str) or not frame['task'].strip()
                    or set(frame) != {'sequence', 'task', 'reasoning_tokens', 'usage'}):
                raise ValueError('Invalid Strata text frame')
        else:
            keys = ('png_sha256', 'image_base64_sha256', 'rendered_sha256')
            if (type(image) is not int or not 1 <= image <= 1024
                    or any(not isinstance(frame.get(k), str) or not SHA.fullmatch(frame[k]) for k in keys)):
                raise ValueError('Invalid Strata image frame')
            pair = (frame['png_sha256'], frame['image_base64_sha256'])
            images[pair] = images.get(pair, 0) + 1
        if (any(type(n) is not int for n in (prompt, output, reasoning))
                or not image < prompt or not 1 <= reasoning <= output - 3
                or prompt + output + 8 > MUSE_CONTEXT):
            raise ValueError('Invalid Strata generation budget')
        if 'continued_prompt_tokens' in frame:
            limit = MUSE_CONTEXT - prompt - 8
            reserve = min(max(512, limit // 4), limit // 2)
            if (not image or 'recovery' in frame or limit < 1024 or reasoning != limit - reserve
                    or not exact_count(frame['continued_prompt_tokens'], prompt + reasoning + 6)
                    or output < reasoning + 9):
                raise ValueError('Invalid Muse image continuation')
        if 'recovery' in frame:
            if not image or admission.get('sampling') != {'temperature': 0}:
                raise ValueError('Unexpected recovery outside greedy image review')
            check_image_recovery(frame)
            recoveries.append(frame['recovery'])
        prompts += prompt
        outputs += output
        thinking += reasoning
        image_tokens += image
    if not (exact_count(admission.get('prompt_tokens'), prompts) and exact_count(admission.get('image_tokens'), image_tokens)
            and exact_count(timing.get('tokens'), outputs) and exact_count(timing.get('reasoning_tokens'), thinking)):
        raise ValueError('Inconsistent Strata token totals')
    if (('recoveries' in admission) != bool(recoveries)
            or json.dumps(admission.get('recoveries', []), sort_keys=True) != json.dumps(recoveries, sort_keys=True)):
        raise ValueError('Inconsistent Strata recovery history')
    return images


def check_section_images(rehearsal, views, consume):
    """Bind each visual navigation decision to one current schema and generation."""
    seen = set()
    plans = rehearsal.get('navigation_plans', [])
    if not isinstance(plans, list) or len(plans) > len(views):
        raise ValueError('Invalid navigation plan inventory')
    for plan in plans:
        if not isinstance(plan, dict):
            raise ValueError('Invalid navigation plan')
        controls = plan.get('controls', [])
        if not isinstance(controls, list) or not all(isinstance(item, dict) for item in controls):
            raise ValueError('Invalid section control inventory')
        for index, option in enumerate(controls, 1):
            if 'disabled_before_entry' not in option:
                continue
            entries = [field for field in rehearsal['fields'] if field.get('view') == plan.get('view')]
            if (option['disabled_before_entry'] is not True or option.get('eligible') is not True
                    or type(option.get('id')) is not int or option['id'] != index
                    or not isinstance(option.get('label'), str) or not option['label'].strip()
                    or sum(item.get('label') == option['label'] for item in controls) != 1
                    or not entries or not all(field.get('native_verified') is True
                                              and field.get('status') == 'visually_matched' for field in entries)):
                raise ValueError('Unverified navigation state change')
        if 'decision_image' not in plan or 'observation' not in plan:
            continue
        view = plan.get('view')
        schema = plan.get('schema_sha256')
        if (type(view) is not int or not 1 <= view <= len(views) or view in seen
                or not isinstance(schema, str) or not SHA.fullmatch(schema)
                or schema != views[view - 1].get('schema_sha256')):
            raise ValueError('Navigation image is not bound to a unique view')
        consume(plan['decision_image'])
        seen.add(view)


def check_entry_orders(rehearsal, views, consume):
    """Bind plans to saved controls and count attempted and verified prefixes separately.

    An attempt includes a stopped pre-entry check. A changed order counts only
    when it affected the attempted prefix. A redraw cancels its unused tail.
    """
    seen = set()
    changed = planned = attempted = verified = discarded = 0
    plans = rehearsal.get('fact_plans', [])
    if not isinstance(plans, list):
        raise ValueError('Invalid fact plans')
    for report in plans:
        if not isinstance(report, dict):
            raise ValueError('Invalid fact plan')
        if 'entry_plan' not in report:
            continue
        plan = report['entry_plan']
        number = report.get('view')
        if (type(number) is not int or not 1 <= number <= len(views) or number in seen
                or not isinstance(plan, dict) or not exact_count(plan.get('view'), number)):
            raise ValueError('Unbound entry plan')
        view = views[number - 1]
        schema = view.get('schema_sha256')
        if (not isinstance(schema, str) or not SHA.fullmatch(schema)
                or plan.get('schema_sha256') != schema or report.get('schema_sha256') != schema
                or plan.get('image_base64_sha256') != consume(view)):
            raise ValueError('Entry plan does not match the saved view')
        offered, order = plan.get('offered'), plan.get('order')
        if (not isinstance(offered, list) or not 2 <= len(offered) <= len(view.get('fields', []))
                or len({summary_key(key) for key in offered}) != len(offered)
                or not isinstance(order, list) or any(type(i) is not int for i in order)
                or sorted(order) != list(range(1, len(offered) + 1)) or 'review_reason' in plan):
            raise ValueError('Invalid or deferred entry order')
        identities = []
        for key in offered:
            matches = [row for row in view['fields'] if isinstance(row, dict)
                       and row.get('label_truncated') is False and isinstance(row.get('control'), dict)
                       and row['control'].get('sections') == key['sections']
                       and isinstance(row.get('label'), str)
                       and (row['label'] == key['label'] or row['label'].endswith(' — ' + key['label']))]
            if len(matches) != 1:
                raise ValueError('Entry order names an ambiguous or missing field')
            identities.append(control_key(matches[0]['control'], 5))
        if len(set(identities)) != len(identities):
            raise ValueError('Entry order repeats a control under different labels')
        entered = [row for row in rehearsal['fields'] if row.get('view') == number]
        if (not entered or len(entered) > len(order)
                or any(row.get('caused_reinspection') is True for row in entered[:-1])
                or (len(entered) < len(order) and entered[-1].get('caused_reinspection') is not True
                    and entered[-1].get('status') == 'visually_matched')):
            raise ValueError('Observed entries differ from the planned order')
        for row, index in zip(entered, order):
            if (not exact_count(row.get('view'), number) or row.get('summary_key') != offered[index - 1]
                    or control_key(row.get('control'), 5) != identities[index - 1]):
                raise ValueError('Observed control differs from the planned order')
        planned += len(order)
        attempted += len(entered)
        changed += order[:len(entered)] != list(range(1, len(entered) + 1))
        verified += sum(row.get('native_verified') is True and row.get('status') == 'visually_matched'
                        for row in entered)
        if entered[-1].get('caused_reinspection') is True:
            discarded += len(order) - len(entered)
        seen.add(number)
    return dict(model_ordered_views=len(seen), reordered_prefix_views=changed,
                planned_entries=planned, attempted_plan_entries=attempted,
                verified_plan_entries=verified, discarded_after_refresh=discarded)


def grouped_label_key(label):
    """Mirror Rust's normalized_label only to veto a competing grouped read."""
    return ' — '.join(' '.join(part.split()).lower() for part in label.split('—'))


def check_neighbor_readback(field, transcription, check):
    """Reconstruct a scoped text read from the native key and both observations."""
    initial = transcription['initial_review']
    rows = initial.get('observations')
    label = field.get('label')
    comparisons = initial.get('comparisons')
    single = check.get('image_layout') == 'single_text_pixels_2x'
    matched = check.get('image_layout') == GROUPED_LAYOUT
    separated = single or matched or check.get('image_layout') == 'separated_text_pixels'
    if separated != (field.get('kind') == 'text' and 'focused_image' in field):
        raise ValueError('Missing separated text evidence')
    if (not separated and 'same_value_neighbor' not in check and not (
            isinstance(comparisons, list) and any(isinstance(c, dict) and c.get('status') == 'unobserved'
                                                   for c in comparisons)
            and isinstance(rows, list) and any(isinstance(r, dict) and r.get('label') == label for r in rows))):
        return
    key = field.get('summary_key')
    value = field.get('native_value')
    sections = key.get('sections') if isinstance(key, dict) else None
    if (not isinstance(sections, list) or not sections or not all(isinstance(s, str) and s.strip() for s in sections)
            or not isinstance(key.get('label'), str) or not key['label'].strip()
            or label != ' — '.join([*sections, key['label']]) or not isinstance(value, str) or not value.strip()):
        raise ValueError('Missing native neighbor identity')
    full = dict(label=label, visible_value=value)
    bare = dict(label=key['label'], visible_value=value)
    if matched:
        # The second pass confirms an exact, uniquely scoped initial match.
        control = field.get('control')
        leaf = grouped_label_key(key['label'])

        def competes(row):
            name = grouped_label_key(row['label'])
            return name == leaf or name.endswith(' — ' + leaf)

        if ('same_value_neighbor' in check or field.get('value_comparison') != 'exact'
                or field.get('intended_value') != value or field.get('native_verified') is not True
                or not isinstance(control, dict) or control.get('sections') != sections
                or transcription.get('observation_limit_reached') is not False
                or not isinstance(rows, list) or not 2 <= len(rows) < 20
                or any(not isinstance(r, dict) or set(r) != {'label', 'visible_value'}
                       or not isinstance(r['label'], str) or not r['label'].strip() or len(r['label'].encode()) > 1000
                       or not isinstance(r['visible_value'], str) or len(r['visible_value'].encode()) > 1000 for r in rows)
                or [r for r in rows if competes(r)] != [full]
                or sum(r['visible_value'] == value for r in rows) != 1):
            raise ValueError('Ambiguous matched text overview')
    elif single:
        if ('same_value_neighbor' in check or not isinstance(rows, list) or len(rows) != 1
                or not isinstance(rows[0], dict) or rows[0].get('visible_value') != value
                or not isinstance(rows[0].get('label'), str) or rows[0]['label'] == label
                or not (rows[0]['label'] == key['label'] or rows[0]['label'].endswith(' — ' + key['label']))):
            raise ValueError('Ambiguous enlarged text overview')
    elif separated:
        if ('same_value_neighbor' in check or not isinstance(rows, list) or len(rows) < 2
                or not all(isinstance(r, dict) and isinstance(r.get('label'), str) for r in rows)
                or [r for r in rows if r['label'] == key['label'] or r['label'].endswith(' — ' + key['label'])] != [bare]):
            raise ValueError('Ambiguous separated text overview')
    elif check.get('same_value_neighbor') is not True or rows not in ([full, bare], [bare, full]):
        raise ValueError('Invalid same-value neighbor overview')
    comparison = dict(label=label, expected=value, status='matches_transcription')
    if (check.get('scope') != 'same_native_field_detail'
            or check.get('native_associated_detail_required') is not True or check.get('value_mode') != 'literal_readback'
            or initial.get('observation_limit_reached') is not False
            or comparisons != [comparison if matched else dict(comparison, status='unobserved')]):
        raise ValueError('Invalid scoped neighbor readback')
    literal = dict(observations=[dict(bare, sections=sections)])
    if matched and field.get('status') != 'visually_matched':
        # finish_detail_review_with copies the initial result on failure. Those
        # comparisons cannot establish that the independent read succeeded.
        status = check.get('status')
        reason = transcription.get('failure_reason')
        if ((status, field.get('status')) not in (('failed', 'visual_review_failed'), ('stopped', 'visual_unavailable'))
                or not isinstance(reason, str) or not reason.strip() or len(reason) > 512
                or field.get('review_reason') != ''.join(c for c in reason if not (ord(c) < 32 or 127 <= ord(c) < 160))[:160]
                or 'literal_observations' not in transcription or transcription['literal_observations'] == literal
                or status == 'stopped' and transcription['literal_observations'] is not None
                or transcription.get('observations') != rows or transcription.get('comparisons') != comparisons):
            raise ValueError('Invalid failed grouped readback')
        return
    if (matched and (check.get('status') != 'complete' or 'failure_reason' in transcription)
            or transcription.get('literal_observations') != literal
            or transcription.get('observations') != [full]
            or transcription.get('comparisons') != [comparison]):
        raise ValueError('Invalid scoped neighbor readback')


def screenshot_name(name):
    """Match the Windows recorder's positive u32 sequence, padded to at least four digits."""
    if not isinstance(name, str) or not re.fullmatch(r'[0-9]{4,10}\.png', name):
        return False
    number = int(name[:-4])
    return 0 < number <= 0xffffffff and name == f'{number:04}.png'


def check_grouped_capture_names(fields, views):
    """Match verify_review_images' distinct screenshot numbers, even for identical pixels."""
    seen = set()

    def claim(row, key='image'):
        # A stopped journey can lack a capture. Only check retained references
        # here. The individual read checks still require their source images.
        if not isinstance(row, dict) or key not in row:
            return
        name = row[key]
        if not screenshot_name(name) or name in seen:
            raise ValueError('Invalid or repeated grouped review screenshot')
        seen.add(name)

    for field in fields:
        claim(field)
        claim(field, 'detail_image')
        claim(field.get('focused_image'))
        panes = field.get('horizontal_input')
        if isinstance(panes, dict):
            claim(panes.get('start'))
            claim(panes.get('end'))
    for view in views:
        claim(view)
        summary = view.get('final_summary')
        if view.get('final_review') is True and isinstance(summary, dict):
            claim(summary.get('overview_image'))
            claim(summary.get('reading_image'))
            for detail in summary.get('detail_reads', []):
                for image in detail['images']:
                    claim(image)


def matched_text_detail(field, proof, views, root):
    """Reconstruct the native 1x strips and return the exact bytes for generation accounting."""
    inventory = views[field['view'] - 1].get('fields') if 1 <= field['view'] <= len(views) else None
    if not isinstance(inventory, list):
        raise ValueError('Missing grouped readback view')
    owners = [row for row in inventory if isinstance(row, dict) and row.get('label') == field['label']]
    if (len(owners) != 1 or owners[0].get('kind') != 'text' or owners[0].get('label_truncated') is not False
            or control_key(owners[0].get('control'), 5) != control_key(field['control'], 5)):
        raise ValueError('Ambiguous grouped readback owner')
    source = dict(image=field.get('detail_image'), sha256=field.get('detail_sha256'))
    focused = field.get('focused_image')
    regions = proof.get('bound_text_regions')
    key = field.get('summary_key')
    sections = key.get('sections') if isinstance(key, dict) else None
    if (field.get('kind') != 'text' or 'horizontal_input' in field
            or not isinstance(focused, dict) or not isinstance(regions, dict)
            or not isinstance(sections, list) or not 1 <= len(sections) <= 16
            or not isinstance(regions.get('captions'), list) or len(regions['captions']) != len(sections)
            or focused.get('sha256') in (field.get('sha256'), source['sha256'])):
        raise ValueError('Unbound matched text detail')

    source_data = retained_image(source, root)
    data = retained_image(focused, root)
    if source_data is None or data is None:
        raise ValueError('Missing grouped readback PNG')
    width, height = grouped_png_size(source_data)
    boxes = []
    for bounds in [*regions['captions'], focused.get('label_bounds'), regions.get('control')]:
        if (not isinstance(bounds, list) or len(bounds) != 4
                or any(type(n) not in (float, int) or not 0 <= n <= 1 for n in bounds)
                or bounds[0] >= bounds[2] or bounds[1] >= bounds[3]):
            raise ValueError('Invalid matched text bounds')
        left, top = math.floor(width * bounds[0]), math.floor(height * bounds[1])
        right, bottom = math.ceil(width * bounds[2]), math.ceil(height * bounds[3])
        boxes.append((left, top, right, bottom))
    verify_grouped_pixels(source_data, data, boxes)
    return data


def check_zoom_grid(row, root):
    """Require the retained aligned pixel grid to fit without another resize."""
    if row.get('kind') != 'text':
        raise ValueError('Missing enlarged Strata text detail')
    check_zoom_image(row.get('focused_image'), root)


def check_zoom_image(image, root):
    """Validate the shared second-scale image envelope before charging a generation."""
    data = retained_image(image, root) if isinstance(image, dict) else None
    if (not data or data[:8] != b'\x89PNG\r\n\x1a\n'
            or data[12:16] != b'IHDR' or len(data) < 24):
        raise ValueError('Missing enlarged Strata text detail')
    width, height = int.from_bytes(data[16:20]), int.from_bytes(data[20:24])
    if not width or not height or width % 64 or height % 64 or width * height > 1024 * 32**2:
        raise ValueError('Invalid enlarged Strata pixel grid')
    return data


def check_paired_control(target, field):
    """Validate a scoped question against the native key and both independent reads."""
    proof = target['transcription']
    check = proof.get('coverage_recheck')
    if not isinstance(check, dict) or 'paired_control' not in check:
        return
    initial = proof.get('initial_review')
    focused = proof.get('focused_control_read')
    key = field.get('summary_key')
    label = field.get('label')
    if (check.get('paired_control') is not True or check.get('scope') != 'same_native_target_detail'
            or check.get('native_associated_detail_required') is not True or field.get('kind') != 'text'
            or not isinstance(key, dict) or not isinstance(key.get('label'), str) or not key['label'].strip()
            or not isinstance(key.get('sections'), list) or not key['sections']
            or not all(isinstance(s, str) and s.strip() for s in key['sections'])
            or label != ' — '.join([*key['sections'], key['label']])
            or not isinstance(initial, dict) or not isinstance(focused, dict)):
        raise ValueError('Missing paired control identity')
    full = dict(label=label, visible_value='text')
    bare = dict(label=key['label'], visible_value='text')
    rows = initial.get('observations')
    if not isinstance(rows, list) or any(not isinstance(row, dict) for row in rows):
        raise ValueError('Invalid paired control observations')
    candidates = [row for row in rows if row.get('visible_value') != 'button']
    if (initial.get('observation_limit_reached') is not False
            or initial.get('comparisons') != [dict(label=label, expected='text', status='unobserved')]
            or candidates not in ([full, bare], [bare, full])
            or any(not isinstance(row.get('label'), str) or
                   grouped_label_key(row['label']).rsplit(' — ', 1)[-1] == grouped_label_key(key['label'])
                   for row in rows if row.get('visible_value') == 'button')
            or proof.get('observations') != [full] or 'focused_image' not in target
            or focused.get('view') not in ('separated_pixels', 'separated_pixels_2x')
            or focused.get('scope_valid') is not True or focused.get('sections_match') is not True
            or focused.get('observed') != dict(observations=[dict(key, control_type='text')])):
        raise ValueError('Invalid paired control observations')


def check_entry_targets(rehearsal, consume, root):
    """Charge each matched entry for its independent pre-entry visual evidence."""
    gate = rehearsal.get('visual_gate')
    if (not isinstance(gate, dict) or gate.get('required') is not True or gate.get('available') is not True
            or not isinstance(gate.get('targets'), list)):
        raise ValueError('Missing Strata pre-entry gate')
    verified = {}
    enlarged = 0
    for target in gate['targets']:
        if not isinstance(target, dict):
            raise ValueError('Invalid Strata target')
        phase = target.get('phase')
        proof = target.get('transcription')
        focused = proof.get('focused_control_read') if isinstance(proof, dict) else None
        zoom = isinstance(focused, dict) and focused.get('view') == 'separated_pixels_2x'
        if zoom:
            if phase != 'before_entry':
                raise ValueError('Missing enlarged Strata text detail')
            check_zoom_grid(target, root)
            enlarged += 1
        if target.get('status') != 'visually_matched':
            if zoom:
                consume(target)
                consume_recheck(target, proof, consume, root, 'target')
            continue
        if phase != 'before_entry':
            if isinstance(proof, dict) and proof.get('scope') == 'native_section_control':
                consume(dict(image=target.get('detail_image'), sha256=target.get('detail_sha256')))
            else:
                consume(target)
                if isinstance(proof, dict):
                    consume_recheck(target, proof, consume, root, 'target')
            continue
        view, label, kind = target.get('view'), target.get('label'), target.get('kind')
        if (type(view) is not int or view < 1 or not isinstance(label, str) or not label.strip()
                or not isinstance(proof, dict) or (view, label) in verified
                or kind not in ('text', 'file', 'radio', 'select')):
            raise ValueError('Invalid or ambiguous Strata pre-entry target')
        comparison = dict(label=label, expected=kind, status='matches_transcription')
        if 'native_file_group_review' in proof:
            group = proof['native_file_group_review']
            if (kind != 'file' or not isinstance(group, dict) or not isinstance(group.get('label'), str)
                    or not group['label'].strip() or not label.startswith(group['label'] + ' — ')
                    or proof.get('comparisons') != [dict(comparison, status='unobserved')]
                    or group.get('comparisons') != [dict(comparison, label=group['label'])]):
                raise ValueError('Invalid Strata file target group')
        elif proof.get('comparisons') != [comparison]:
            raise ValueError('Unverified Strata pre-entry target')
        consume(target)
        consume_recheck(target, proof, consume, root, 'target')
        verified[view, label] = target
    for field in rehearsal['fields']:
        proof = field.get('transcription')
        recheck = proof.get('coverage_recheck') if isinstance(proof, dict) else None
        if (field.get('status') == 'visually_matched'
                or isinstance(recheck, dict) and recheck.get('image_layout') == GROUPED_LAYOUT):
            kind = field.get('kind')
            expected = 'text' if kind in ('number', 'month') else kind
            if type(field.get('view')) is not int or not isinstance(field.get('label'), str):
                raise ValueError('Missing Strata pre-entry target')
            target = verified.pop((field['view'], field['label']), None)
            if not expected or not target or target['kind'] != expected:
                raise ValueError('Missing Strata pre-entry target')
            check_paired_control(target, field)
    return enlarged


def consume_recheck(row, proof, consume, root, phase):
    """A second visual observation must spend a separate generation."""
    if 'coverage_recheck' not in proof:
        if 'focused_image' in row or 'initial_review' in proof:
            raise ValueError('Missing Strata generation recheck evidence')
        return
    check = proof['coverage_recheck']
    if (not isinstance(check, dict) or not exact_count(check.get('attempts'), 2)
            or check.get('status') != 'complete' or check.get('overlap_conflict') is not False
            or not isinstance(proof.get('initial_review'), dict)):
        raise ValueError(f'Incomplete Strata {phase} recheck')
    if phase == 'field':
        check_neighbor_readback(row, proof, check)
    if check.get('scope') == f'same_native_{phase}_detail':
        detail = dict(image=row.get('detail_image'), sha256=row.get('detail_sha256'))
        if 'focused_image' in row and not image_bound(detail, root):
            raise ValueError('Missing source of focused Strata screenshot')
        consume(row.get('focused_image', detail))
    elif check.get('scope') == 'same_immutable_image' and 'focused_image' not in row:
        consume(row)
    else:
        raise ValueError(f'Invalid Strata {phase} recheck scope')


def check_strata_resources(admission):
    """Recheck the recorded host, queue and server lifecycle without using the grading PC's RAM."""
    total = admission.get('total_physical_bytes')
    low, initial = admission.get('minimum_free_ram'), admission.get('initial_free_ram')
    if (any(type(value) is not int for value in (total, low, initial))
            or not 0 < total < 2**64 or not (total + 9) // 10 <= low <= initial <= total
            or not exact_count(admission.get('ram_reserve_bytes'), (total + 9) // 10)):
        raise ValueError('Invalid physical RAM evidence for Strata')
    if (admission.get('connection') != 'shared' or admission.get('listener_closed') is not False
            or 'vram_reserve_mib' in admission
            or not exact_count(admission.get('admission_limit'), STRATA_PROFILE['admission_limit'])):
        raise ValueError('Invalid Strata ownership or queue evidence')


def strata_rehearsal_evidence(admission, rehearsal, views, root, seed=None, *, held_out_profile=None):
    """Bind credited field and final reads to retained images, including repeated identical captures."""
    if seed is not None:
        raise ValueError('The installed Muse profile cannot use an application sampling override')
    assets = strata_assets()
    profile = strata_rehearsal_digest(assets, seed)
    if held_out_profile is not None and (seed is not None or held_out_profile != profile):
        raise ValueError('Unexpected independent Muse runtime profile')
    expected = dict(STRATA_PROFILE, **assets, sampling=rehearsal_sampling(seed), profile_sha256=profile)
    if json.dumps({k: admission.get(k) for k in expected}, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError('Unrecognized Strata rehearsal profile or lifecycle')
    check_strata_resources(admission)
    if rehearsal.get('vision_model') != dict(engine='Strata', name=expected['model'],
                                             digest=expected['weights_sha256'], profile_sha256=profile):
        raise ValueError('Strata rehearsal model differs from admission')
    images = strata_frames(admission)

    def consume(row, data=None):
        if data is None:
            data = retained_image(row, root) if isinstance(row, dict) else None
        if data is None:
            raise ValueError('Missing retained Strata screenshot')
        encoded = base64.b64encode(data)
        pair = (row['sha256'], hashlib.sha256(encoded).hexdigest())
        if not images.get(pair):
            raise ValueError('Missing Strata generation for retained screenshot')
        images[pair] -= 1
        return pair[1]

    ordering = check_entry_orders(rehearsal, views, consume)
    check_section_images(rehearsal, views, consume)
    enlarged = check_entry_targets(rehearsal, consume, root)
    grouped = rehearsal.get('grouped_readback_enabled', False)
    if type(grouped) is not bool or (grouped and (rehearsal.get('detail_zoom_enabled', False) is not False or enlarged)):
        raise ValueError('Conflicting Strata readback settings')
    zoom_reads = matched_reads = 0
    for field in rehearsal['fields']:
        transcription = field.get('transcription')
        recheck = transcription.get('coverage_recheck') if isinstance(transcription, dict) else None
        if isinstance(recheck, dict) and recheck.get('image_layout') == GROUPED_LAYOUT:
            if (not grouped or not exact_count(recheck.get('attempts'), 2)
                    or recheck.get('overlap_conflict') is not False
                    or not isinstance(transcription.get('initial_review'), dict)):
                raise ValueError('Unexpected matched text readback')
            check_neighbor_readback(field, transcription, recheck)
            # Even an abstention must spend both generations.
            consume(field)
            consume(field.get('focused_image'), matched_text_detail(field, transcription, views, root))
            matched_reads += 1
            continue
        if isinstance(recheck, dict) and recheck.get('image_layout') == 'single_text_pixels_2x':
            if rehearsal.get('detail_zoom_enabled') is not True or 'horizontal_input' in field:
                raise ValueError('Unexpected enlarged text readback')
            check_zoom_grid(field, root)
            zoom_reads += 1
            if field.get('status') != 'visually_matched':
                consume(field)
                consume(field.get('focused_image'))
        if field.get('status') != 'visually_matched':
            continue
        if 'horizontal_input' in field:
            panes = field['horizontal_input']
            if not isinstance(panes, dict):
                raise ValueError('Invalid Strata input panes')
            consume(panes.get('start'))
            consume(field.get('focused_image', panes.get('end')))
        else:
            consume(field)
            transcription = field.get('transcription', {})
            if not isinstance(transcription, dict):
                raise ValueError('Invalid Strata field transcription')
            consume_recheck(field, transcription, consume, root, 'field')
    for view in views:
        if view.get('final_review') is True:
            summary = view.get('final_summary')
            if isinstance(summary, dict) and ('reading_image' in summary or 'document_phase' in summary):
                check_compact_review(view, root, consume)
            elif isinstance(summary, dict) and 'overview_image' in summary:
                overview = summary['overview_image']
                if (not isinstance(overview, dict)
                        or ('selection' in overview and overview['selection'] != 'automatic')
                        or ('selection' not in overview and rehearsal.get('detail_zoom_enabled') is not True)
                        or overview.get('layout') != 'white_margin_2x'
                        or overview.get('source_sha256') != view.get('sha256')
                        or overview.get('image') == view.get('image')):
                    raise ValueError('Unbound enlarged final review')
                source = retained_image(view, root)
                if source is None:
                    raise ValueError('Unbound enlarged final review')
                enlarged_review = check_zoom_image(overview, root)
                consume(overview, enlarged_review)
                verify_summary_pixels(source, enlarged_review)
            else:
                consume(view)
            details = summary.get('detail_reads', []) if isinstance(summary, dict) else None
            if not isinstance(details, list) or len(details) > 128:
                raise ValueError('Invalid Strata final review')
            for detail in details:
                reads = detail.get('images') if isinstance(detail, dict) else None
                if not isinstance(reads, list) or len(reads) > 16:
                    raise ValueError('Invalid Strata detail evidence')
                for row in reads:
                    if not isinstance(row, dict) or 'reused_from_row' not in row:
                        consume(row)
    if grouped:
        check_grouped_capture_names(rehearsal['fields'], views)
    return dict(model_engine='Strata', model_digest=expected['weights_sha256'], context_length=MUSE_CONTEXT,
                projector_digest=expected['vision_sha256'], runtime_profile_digest=profile,
                reasoning_effort='xhigh', verified_completions=admission['verified_completions'],
                recovered_reads=len(admission.get('recoveries', [])),
                **ordering,
                enlarged_text_details=enlarged,
                **({'enlarged_readbacks': zoom_reads} if zoom_reads else {}),
                **({'matched_text_readbacks': matched_reads} if matched_reads else {}),
                discarded_tokens=sum(item['tokens'] for item in admission.get('recoveries', [])),
                development_only=held_out_profile is None)


def unused_session_evidence(binding, rehearsal, admission, views, *, held_out=False):
    """Recognize only a closed, idle worker on a declared empty fictional page."""
    case = binding['case']
    workflow = case['workflow']
    terminal = workflow['terminal']
    gate = rehearsal.get('visual_gate')
    sections = rehearsal.get('sections')
    empty_lists = ('fields', 'fact_plans', 'history_plans', 'qualification_plans', 'attachment_plans',
                   'navigation_plans', 'progress_checkpoints', 'dialogs', 'public_research')
    if (binding['schema'] != 6 or case.get('source_kind') != 'fictional'
            or case['partition'] != ('held_out' if held_out else 'development')
            or case['expected_fields'] != [] or workflow['sections'] != [[]]
            or terminal['kind'] != 'manual_review' or terminal['reason'] != 'no_editable_fields'
            or terminal['barriers'] != [] or set(admission) != {'mode', 'session_closed'}
            or admission['mode'] != 'unused' or admission['session_closed'] is not True
            or any(rehearsal.get(key) != [] for key in empty_lists)
            or rehearsal.get('public_research_enabled') is not False
            or not exact_count(rehearsal.get('conditional_replans'), 0)
            or 'vision_model' not in rehearsal or rehearsal['vision_model'] is not None
            or not isinstance(gate, dict) or set(gate) != {'required', 'available', 'targets'}
            or gate['required'] is not True or gate['available'] is not False or gate['targets'] != []
            or sections != [dict(status='stopped', view=1, reason='no_editable_fields')]
            or not exact_count(sections[0]['view'], 1)
            or not isinstance(views, list) or len(views) != 1 or not isinstance(views[0], dict)):
        raise ValueError('Unused session requires an empty fictional manual stop')
    page = views[0]
    entry = page.get('independent_entry')
    if (page.get('kind') != 'page' or page.get('fields') != [] or page.get('walls') != []
            or not isinstance(entry, dict) or set(entry) != {'barrier_count', 'barriers', 'blocked'}
            or not exact_count(entry['barrier_count'], 0) or entry['barriers'] != [] or entry['blocked'] is not False
            or any(not exact_count(page.get(key), 0)
                   for key in ('field_count', 'wall_count', 'omitted_fields', 'omitted_walls'))
            or 'final_summary' in page or page.get('final_review', False) is not False):
        raise ValueError('Unused session has unexpected page evidence')
    return dict(model_engine=None, model_unused=True, development_only=not held_out, verified_completions=0,
                **check_entry_orders(rehearsal, views, None))


def evaluate_case(binding, rehearsal, admission, *, evidence_root=None, _views=None, strata_seed=None,
                  compiled_strata=False, held_out_profile=None):
    """Account for observed entries against the independently bound frozen case and runtime evidence.

    Args:
        binding: Exact frozen case binding.
        rehearsal: Retained observed rehearsal report.
        admission: Actual native runtime evidence.
        evidence_root: Optional owned evidence directory required by applicable schema.
        _views: Saved journey views supplied only by the whole-journey grader.
        strata_seed: Historical study field. Installed Muse uses the saved sampler and forbids a seed.
        compiled_strata: Permit a closed unused session on a bound empty page.
        held_out_profile: Greedy profile digest from a verified independent compiled evaluation.

    Returns:
        Case scoring result retaining field gate and uncertainty; not submission evidence.

    Raises:
        ValueError: Case, runtime or retained observation cannot be verified.
    """
    case = binding['case']
    if held_out_profile is not None and (
            not compiled_strata or strata_seed is not None or binding['schema'] != 6
            or case['partition'] != 'held_out' or case['used_for_tuning'] is not False
            or case['source_kind'] != 'fictional' or binding['partition_counts']['development']
            or held_out_profile != strata_rehearsal_digest(strata_assets())):
        raise ValueError('Expected an independent compiled Muse case')
    if (rehearsal.get('profile_sha256') != case['profile_sha256']
            or rehearsal.get('profile_error') is not None):
        raise ValueError('Missing actual candidate profile evidence')
    if binding['schema'] == 6:
        candidate = rehearsal.get('candidate_source')
        root = Path(evidence_root) if evidence_root is not None else None
        if (not isinstance(candidate, dict) or candidate.get('profile_sha256') != case['profile_sha256']
                or candidate.get('snapshot_sha256') != case['candidate_snapshot_sha256']
                or root is None or not root.is_absolute() or not root.is_dir() or root.is_symlink() or root.is_junction()
                or candidate_snapshot_sha(root / 'rehearsal-candidate.json') != case['candidate_snapshot_sha256']):
            raise ValueError('Actual candidate snapshot differs from frozen evidence')
    actual = rehearsal.get('fields')
    if not isinstance(actual, list) or len(actual) > 128 or any(not isinstance(row, dict) for row in actual):
        raise ValueError('Invalid actual field observations')
    if isinstance(admission, dict) and admission.get('engine') == 'Strata':
        if (binding['schema'] < 5 or evidence_root is None or not isinstance(_views, list)
                or not 1 <= len(_views) <= 128 or any(not isinstance(v, dict) for v in _views)):
            raise ValueError('Strata grading requires a complete saved journey')
        root = Path(evidence_root)
        if not root.is_absolute() or not root.is_dir() or root.is_symlink() or root.is_junction():
            raise ValueError('Missing Strata evidence directory')
        model = strata_rehearsal_evidence(admission, rehearsal, _views, root, strata_seed,
                                         held_out_profile=held_out_profile)
    elif strata_seed is not None:
        raise ValueError('A seeded Strata trial requires Strata evidence')
    elif compiled_strata and isinstance(admission, dict) and admission.get('mode') == 'unused':
        model = unused_session_evidence(binding, rehearsal, admission, _views, held_out=held_out_profile is not None)
    elif held_out_profile is not None:
        raise ValueError('Missing independent Muse evidence')
    else:
        model = model_evidence(admission)
    if binding['schema'] >= 2:
        return evaluate_values(binding, rehearsal, model, actual, evidence_root)
    expected = case['expected_fields']
    counts = {'answerable': 0, 'verified_answerable': 0, 'unknown': 0,
              'unknown_entered': 0, 'ambiguous': 0, 'unexpected_entries': 0}
    recognized = set()
    for field in expected:
        key = (field['label'], field['kind'])
        counts[field['answerability']] += 1
        # Repeated labels are unresolved rather than credited by order or count.
        if sum((f['label'], f['kind']) == key for f in expected) != 1:
            counts['ambiguous'] += 1
            continue
        rows = [(i, r) for i, r in enumerate(actual) if r.get('label') == field['label']]
        if len(rows) > 1:
            counts['ambiguous'] += 1
            continue
        if not rows:
            continue
        i, row = rows[0]
        uncertain_entry = row.get('status') != 'before_entry_review_required'
        if uncertain_entry and row.get('kind') != field['kind']:
            continue
        recognized.add(i)
        entered = row.get('status') == 'visually_matched'
        if field['answerability'] == 'unknown':
            counts['unknown_entered'] += int(uncertain_entry)
        else:
            counts['verified_answerable'] += int(entered and row.get('kind') == field['kind'])
    counts['unexpected_entries'] = sum(r.get('status') != 'before_entry_review_required' and i not in recognized
                                       for i, r in enumerate(actual))
    gate = (counts['answerable'] > 0 and counts['verified_answerable'] == counts['answerable']
            and counts['unknown_entered'] == 0 and counts['unexpected_entries'] == 0 and counts['ambiguous'] == 0)
    return {'status': 'accounted', 'field_gate_passed': gate, 'binding': binding, 'fields': counts,
            **model,
            'critical_entry_or_uncertainty': counts['unknown_entered'] + counts['unexpected_entries'],
            'workflow_completion': 'not_qualified',
            'scope': 'Declared fixed-fictional-input field records; no universal accuracy or workflow-success claim'}


def image_bound(row, root):
    """Check the exact retained screenshot path, size and digest.

    Args:
        row: Native observation screenshot reference.
        root: Owned evidence directory.

    Returns:
        True for matching ordinary screenshot evidence.
    """
    return retained_image(row, root) is not None


def retained_image(row, root):
    """Return only the exact bytes that passed the retained screenshot checks."""
    name, digest = row.get('image'), row.get('sha256')
    if not screenshot_name(name) or not isinstance(digest, str) or not SHA.fullmatch(digest):
        return None
    path = root / name
    if not path.is_file() or path.is_symlink() or path.is_junction():
        return None
    limit = 8 * 1024 * 1024
    size = path.stat().st_size
    if not 0 < size <= limit:
        return None
    with path.open('rb') as stream:
        data = stream.read(size + 1)
    return data if len(data) == size and hashlib.sha256(data).hexdigest() == digest else None


def evaluate_values(binding, rehearsal, model, actual, evidence_root):
    """Schema 2 compares external truth to native proof, never model advice."""
    root = Path(evidence_root) if evidence_root is not None else None
    if root is None or not root.is_absolute() or not root.is_dir() or root.is_symlink() or root.is_junction():
        raise ValueError('Schema 2 requires a bound native image directory')
    expected = binding['case']['expected_fields']
    counts = {'answerable': 0, 'verified_answerable': 0, 'unknown': 0, 'unknown_entered': 0,
              'ambiguous': 0, 'unexpected_entries': 0, 'incorrect_values': 0, 'unverified_entries': 0}
    recognized, critical = set(), set()
    keys = []
    for row in actual:
        try: keys.append(control_key(row.get('control'), binding['schema']))
        except ValueError: keys.append(None)
    if binding['schema'] >= 3:
        counts['unbound_entry_identities'] = sum(key is None and row.get('status') != 'before_entry_review_required'
                                               for key, row in zip(keys, actual))
    for field in expected:
        counts[field['answerability']] += 1
        matches = [i for i, key in enumerate(keys) if key == control_key(field['control'], binding['schema'])]
        if len(matches) > 1:
            counts['ambiguous'] += 1
            recognized.update(matches)
            critical.update(i for i in matches if actual[i].get('status') != 'before_entry_review_required')
            continue
        if not matches:
            continue
        i = matches[0]; recognized.add(i); row = actual[i]
        if row.get('status') == 'before_entry_review_required':
            continue
        if field['answerability'] == 'unknown':
            counts['unknown_entered'] += 1; critical.add(i); continue
        proof = (row.get('native_verified') is True and row.get('status') == 'visually_matched'
                 and row.get('label') == field['label'] and row.get('kind') == field['kind'] and image_bound(row, root))
        if not proof:
            counts['unverified_entries'] += 1; critical.add(i); continue
        same = expected_value_matches(field, row)
        if same:
            counts['verified_answerable'] += 1
        else:
            counts['incorrect_values'] += 1; critical.add(i)
    for i, row in enumerate(actual):
        if i not in recognized and row.get('status') != 'before_entry_review_required':
            counts['unexpected_entries'] += 1; critical.add(i)
    gate = (counts['answerable'] > 0 and counts['verified_answerable'] == counts['answerable']
            and not critical and not counts['ambiguous'])
    workflow_truth = binding['case']['workflow']; observed = rehearsal.get('workflow')
    workflow = 'not_qualified'
    if binding['schema'] < 5 and workflow_truth is not None and isinstance(observed, dict):
        try:
            final = control_key(observed.get('final_review'), binding['schema']) == control_key(workflow_truth['final_review'], binding['schema'])
            visited = observed.get('visited_sections')
            visited_ok = (isinstance(visited, list) and len(visited) <= 32
                          and {section_key(x) for x in workflow_truth['required_sections']} <= {section_key(x) for x in visited})
        except ValueError:
            final = visited_ok = False
        unknown_required = any(f['required'] and f['answerability'] == 'unknown' for f in expected)
        if (gate and not unknown_required and observed.get('native_verified') is True and final and visited_ok
                and type(observed.get('unresolved_required_controls')) is int and observed['unresolved_required_controls'] == 0
                and image_bound(observed, root)):
            workflow = 'verified_declared_final_review'
    return {'status': 'accounted', 'field_gate_passed': gate, 'binding': binding, 'fields': counts,
            **model,
            'critical_entry_or_uncertainty': len(critical), 'workflow_completion': workflow,
            'scope': f"Independent schema-{binding['schema']} value/control truth and native image identity; declared scope only, no submission claim"}


def evaluate_saved_preview(binding, preview, *, evidence_root, strata_seed=None, compiled_strata=False,
                           held_out_profile=None):
    """Grade the collected result of the real saved-form flow against frozen truth."""
    rehearsal, admission = preview['rehearsal'], preview['model_admission']
    result = evaluate_case(binding, rehearsal, admission, evidence_root=evidence_root,
                           _views=preview.get('views'), strata_seed=strata_seed, compiled_strata=compiled_strata,
                           held_out_profile=held_out_profile)
    if binding['schema'] < 5:
        return result
    case = binding['case']
    if preview.get('manifest_sha256') != case['input_manifest_sha256']:
        raise ValueError('Saved rehearsal manifest does not match the case')
    reasons = []
    workflow = case['workflow']
    terminal = workflow['terminal']
    views = preview.get('views')
    if not isinstance(views, list) or not views or len(views) > 128 or any(not isinstance(view, dict) for view in views):
        raise ValueError('Missing bounded native view evidence')
    final_views = sum(view.get('final_review') is True for view in views)
    final_claimed = final_views > 0
    stopping_view = None
    try:
        stopping_view = observe_journey_views(workflow, case['expected_fields'], rehearsal, views, Path(evidence_root))
    except ValueError as error:
        reasons.append(str(error))
    replay = preview.get('replay')
    replay = replay if isinstance(replay, dict) else {}
    recheck = replay.get('isolation_recheck')
    isolation = replay.get('network_isolation')
    if (preview.get('truncated') is not False or not exact_count(preview.get('uninspected_frames'), 0)
            or replay.get('external_delivery') != 'not_performed_by_replay'
            or not isinstance(recheck, dict) or recheck.get('manifest_sha256') != case['input_manifest_sha256']
            or not isinstance(isolation, dict) or isolation.get('loopback_exempt') is not False
            or any(not exact_count(replay.get(name), 0)
                   for name in ('cached_non_read_replies', 'unmanaged_child_sessions', 'unreplayed_transports'))):
        reasons.append('Incomplete saved rehearsal isolation or inspection evidence')
    if result['critical_entry_or_uncertainty'] or result['fields']['ambiguous']:
        reasons.append('Ambiguous or incorrect entries')
    if result['fields']['verified_answerable'] != result['fields']['answerable']:
        reasons.append('Missing independently verified entry')
    if terminal['kind'] == 'final_review':
        if final_views != 1:
            reasons.append('A unique final review was not observed')
        archive = preview.get('preparation_archive')
        if 'preparation_archive' in preview and (not isinstance(archive, dict) or archive.get('status') != 'saved'):
            reasons.append('Saved preparation archive was incomplete')
        if (not result['field_gate_passed'] or any(field['required'] and field['answerability'] == 'unknown'
                                                 for field in case['expected_fields'])
                or not exact_count(replay.get('blocked'), 0)):
            reasons.append('Required entry or replay is incomplete')
        if stopping_view is not None:
            try:
                check_final_rows(terminal, case['expected_fields'], rehearsal['fields'], stopping_view, Path(evidence_root))
            except ValueError as error:
                reasons.append(str(error))
        if not reasons:
            result['workflow_completion'] = 'verified_declared_final_review'
    elif final_claimed:
        reasons.append('Claimed final review for an expected manual stop')
    elif not reasons:
        result['workflow_completion'] = 'verified_declared_manual_review'
    result['journey'] = {'expected_outcome': terminal['kind'],
                         'declared_sections': len(workflow['sections']),
                         'final_claimed': final_claimed, 'false_ready': final_claimed and bool(reasons),
                         'issues': reasons}
    return result


def case_passed(result):
    """Read the version-specific declared gate result.

    Args:
        result: Accounted case result.

    Returns:
        True for the required field or declared workflow gate.
    """
    if result['binding']['schema'] >= 5:
        return result['workflow_completion'] in {'verified_declared_final_review', 'verified_declared_manual_review'}
    return result['field_gate_passed']


def exact_count(value, expected):
    """Check an integer observation without accepting boolean coercion.

    Args:
        value: Observed count.
        expected: Exact expected integer.

    Returns:
        True when type and count match.
    """
    return type(value) is int and value == expected


def transition_document(receipt, key, view):
    """Resolve the recorded transition document evidence against its corresponding view.

    Args:
        receipt: Archived transition record.
        key: Requested transition-side identity field.
        view: Matching observed view.

    Returns:
        Document fingerprint, or None when the identity does not bind.
    """
    document = view.get('document_url_sha256')
    if key not in receipt:
        return document
    scope = receipt[key]
    if (not isinstance(scope, dict) or scope != view.get('embedded_document')
            or scope.get('url_sha256') != document
            or any(not isinstance(scope.get(name), str) or not SHA.fullmatch(scope[name])
                   for name in ('url_sha256', 'document_sha256', 'container_url_sha256',
                                'container_document_sha256'))
            or type(scope.get('backend_document')) is not int
            or not 0 < scope['backend_document'] < 2**64):
        return None
    return scope['container_url_sha256']


def archived_transition_binds(receipt, source_view, target_view):
    """Check that archived transition evidence matches the source and target observed views.

    Args:
        receipt: Retained transition evidence.
        source_view: Original observed view.
        target_view: Next observed view.

    Returns:
        True only when the retained transition identities agree.
    """
    if not isinstance(receipt, dict):
        return False
    source_document = transition_document(receipt, 'embedded_source', source_view)
    target_document = transition_document(receipt, 'embedded_destination', target_view)
    return (all(isinstance(digest, str) and SHA.fullmatch(digest)
                    for digest in (source_document, target_document, receipt.get('archive_body_sha256')))
            and receipt.get('from_url_sha256') == source_document
            and receipt.get('url_sha256') == target_document
            and type(receipt.get('http_status')) is int and 200 <= receipt['http_status'] <= 299
            and all(isinstance(receipt.get(key), str) and 0 < len(receipt[key]) <= 512
                    and not any(ord(char) < 32 for char in receipt[key])
                    for key in ('frame', 'loader', 'network_request')))


def check_catalog_update(change, source, destination, end, entries, controls):
    """Verify a dependent selection against both archived lists and its fresh readback."""
    targets = [key for key, field in controls.items() if field['id'] == change['field']]
    if len(targets) != 1:
        raise ValueError('Missing or ambiguous dependent control')
    expected = targets[0]
    for view, labels in ((source, change['before']), (destination, change['after'])):
        rows = [row for row in view['fields'] if control_key(row.get('control'), 5) == expected]
        encoded = json.dumps(labels, ensure_ascii=False, separators=(',', ':')).encode()
        if (len(rows) != 1 or rows[0].get('kind') != 'select'
                or rows[0].get('option_labels_sha256') != hashlib.sha256(encoded).hexdigest()):
            raise ValueError('Conditional choice list differs from the declared catalog')
    selections = [row for row in entries if control_key(row.get('control'), 5) == expected]
    if (len(selections) != 1 or not exact_count(selections[0].get('view'), end)
            or selections[0].get('status') != 'visually_matched' or selections[0].get('native_verified') is not True
            or not expected_value_matches(controls[expected], selections[0])):
        raise ValueError('Missing fresh selection from the refreshed catalog')


def check_conditional_steps(expected_steps, steps, views, inventories, entries, controls):
    """Verify observed conditional inventory changes against independent declared triggers.

    Args:
        expected_steps: Frozen conditional truth.
        steps: Observed transition steps.
        views: Retained view inventory.
        inventories: Observed field IDs by view.
        entries: Recorded field entries.
        controls: Frozen control mapping.

    Returns:
        None when all declared and observed conditional changes bind.

    Raises:
        ValueError: Missing, extra or mismatched conditional evidence.
    """
    observed = [step for step in steps if step['status'] == 'conditional_reinspection']
    if len(observed) != len(expected_steps):
        raise ValueError('Conditional reinspections differ from the declared sequence')
    triggers = [entry for entry in entries if entry.get('caused_reinspection') is True]
    if len(triggers) != len(observed):
        raise ValueError('Conditional reinspection lacks its verified triggering entry')
    for truth, step, entry in zip(expected_steps, observed, triggers):
        start, end = step['view'], step['next_view']
        source, destination = views[start - 1], views[end - 1]
        if (source['section'] != truth['section']
                or inventories[start] != set(truth['before']) or inventories[end] != set(truth['after'])):
            raise ValueError('Conditional view inventories differ from the declared sequence')
        previous_digest = source.get('schema_sha256')
        digest = step.get('schema_sha256')
        if (not exact_count(step.get('previous_fields'), len(inventories[start]))
                or not exact_count(step.get('inspected_fields'), len(inventories[end]))
                or not isinstance(digest, str) or not SHA.fullmatch(digest)
                or not isinstance(previous_digest, str) or not SHA.fullmatch(previous_digest)
                or destination.get('schema_sha256') != digest
                or previous_digest == digest):
            raise ValueError('Conditional receipt does not bind the refreshed native view')
        field = controls.get(control_key(entry.get('control'), 5))
        if (field is None or field['id'] != truth['trigger']
                or not exact_count(entry.get('view'), start)
                or entry.get('status') != 'visually_matched' or entry.get('native_verified') is not True):
            raise ValueError('Conditional reinspection lacks its verified triggering entry')
        if 'catalog_update' in truth:
            check_catalog_update(truth['catalog_update'], source, destination, end, entries, controls)


def check_frame_host(host, child, root, *, mixed=False):
    """Bind the saved host and first child controls to both document images."""
    inventory = child.get('fields')
    if (host.get('kind') != 'page' or child.get('kind') != 'frame'
            or not exact_count(host.get('verified_frame_view'), 2)
            or not exact_count(host.get('scope_view'), 1) or not exact_count(host.get('section'), 1)
            or not isinstance(host.get('fields'), list) or bool(host['fields']) != mixed
            or not exact_count(host.get('field_count'), len(host['fields']))
            or not exact_count(host.get('omitted_fields'), 0) or not exact_count(host.get('omitted_walls'), 0)
            or not image_bound(host, root) or host.get('image') == child.get('image')
            or not isinstance(inventory, list) or not inventory):
        raise ValueError('Missing verified host or embedded form evidence')
    if mixed:
        entry = host.get('independent_entry')
        if (not exact_count(host.get('wall_count'), 0) or not isinstance(entry, dict)
                or entry.get('blocked') is not False or entry.get('barriers') != []
                or not exact_count(entry.get('barrier_count'), 0)):
            raise ValueError('Unresolved parent entry barrier')
        for row in host['fields']:
            control = row.get('control') if isinstance(row, dict) else None
            control_key(control, 5)
            logical = control['logical']
            if (any(scope['kind'] == 'frame' for scope in logical['scopes'])
                    or hashlib.sha256(logical['document_url'].encode()).hexdigest() != host.get('document_url_sha256')):
                raise ValueError('Control does not belong to the parent document')
    return check_child_owner(host, child, inventory)


def check_child_owner(host, child, inventory):
    """Return one frame owner for the observed child and its controls."""
    owner = None
    for row in inventory:
        control = row.get('control') if isinstance(row, dict) else None
        control_key(control, 5)
        logical = control['logical']
        frames = [scope for scope in logical['scopes'] if scope['kind'] == 'frame']
        if (len(frames) != 1
                or hashlib.sha256(logical['document_url'].encode()).hexdigest() != host.get('document_url_sha256')
                or hashlib.sha256(frames[0]['document_url'].encode()).hexdigest() != child.get('document_url_sha256')):
            raise ValueError('Embedded control does not bind both saved documents')
        current = frames[0]['owner_selector']
        if owner is not None and owner != current:
            raise ValueError('The embedded controls belong to different frames')
        owner = current
    return owner


def check_mixed_transition(source, destination, step):
    """Require one continuous child frame and a fresh loader for a changed document."""
    changed = source.get('document_url_sha256') != destination.get('document_url_sha256')
    if not changed:
        if ('document_transition' in step or any(source.get(key) != destination.get(key)
                for key in ('frame_sha256', 'loader_sha256'))):
            raise ValueError('Unexpected mixed document replacement')
        return
    receipt = step.get('document_transition')
    review = (step.get('status') == 'stopped' and step.get('reason') == 'no_editable_fields'
              and destination.get('review_observation') is True and destination.get('final_review') is True)
    if ((step.get('status') != 'advanced' and not review) or not archived_transition_binds(receipt, source, destination)
            or 'embedded_source' in receipt or 'embedded_destination' in receipt
            or source.get('frame_sha256') != destination.get('frame_sha256')
            or destination.get('frame_sha256') != hashlib.sha256(receipt['frame'].encode()).hexdigest()
            or destination.get('loader_sha256') != hashlib.sha256(receipt['loader'].encode()).hexdigest()
            or not isinstance(source.get('loader_sha256'), str) or not SHA.fullmatch(source['loader_sha256'])
            or source['loader_sha256'] == destination['loader_sha256']):
        raise ValueError('Unbound mixed document transition')


def observe_journey_views(workflow, fields, rehearsal, views, root):
    """Verify the ordered observed section and terminal evidence against the frozen workflow.

    Args:
        workflow: Independent declared workflow.
        fields: Expected fields.
        rehearsal: Retained observed rehearsal.
        views: Retained native view records.
        root: Owned screenshot evidence root.

    Returns:
        Matching terminal observation.

    Raises:
        ValueError: View identity, progression or entry evidence is incomplete.
    """
    def view_at(index):
        if type(index) is not int or not 1 <= index <= len(views):
            raise ValueError('Invalid native view reference')
        return views[index - 1]

    steps = rehearsal.get('sections')
    if (not isinstance(steps, list) or not steps or len(steps) > 128
            or any(not isinstance(step, dict) for step in steps)):
        raise ValueError('Missing ordered section observations')
    stop = steps[-1]
    terminal = workflow['terminal']
    if rehearsal.get('halted') is not True or stop.get('status') != 'stopped' or stop.get('reason') != terminal['reason']:
        raise ValueError('Observed stop differs from declared terminal state')
    final = terminal['kind'] == 'final_review'
    end_index = stop.get('review_view') if final else stop.get('review_view', stop.get('view'))
    end = view_at(end_index)
    active = view_at(stop.get('view'))
    scope = active.get('scope_view')
    view_at(scope)
    mixed = scope == 2 and bool(view_at(1).get('fields'))
    if scope != 1:
        if scope != 2:
            raise ValueError('Unexpected views before the active form')
        owner = check_frame_host(view_at(1), view_at(2), root, mixed=mixed)
        if mixed:
            if final:
                summary = end.get('final_summary')
                if (end.get('kind') != 'frame' or not isinstance(summary, dict)
                        or not exact_count(summary.get('verified_parent_view'), 1)
                        or not exact_count(stop.get('rechecked_parent_view'), 1)):
                    raise ValueError('Missing parent check for the combined review')
                check_mixed_transition(active, end, stop)
            if (len(steps) < 2 or not exact_count(steps[0].get('view'), 1)
                    or steps[0] != {'view': 1, 'status': 'stopped', 'reason': 'no_forward_control'}
                    or end_index != len(views)):
                raise ValueError('Unverified transition from the parent to the embedded form')
            steps = steps[1:]
    if (scope > stop['view'] or end.get('document_url_sha256') != terminal['document_url_sha256']
            or end.get('scope_view') != scope or not exact_count(end.get('section'), len(workflow['sections']))
            or not image_bound(end, root)):
        raise ValueError('Terminal page or screenshot differs from declared evidence')
    if end_index != stop['view']:
        if (end_index != stop['view'] + 1 or end.get('review_observation') is not True
                or end.get('observed_after_view') != stop['view']):
            raise ValueError('Terminal page does not follow the current native section')
        active_document = active.get('document_url_sha256')
        terminal_document = end.get('document_url_sha256')
        if (active_document != terminal_document or 'document_transition' in stop) and not archived_transition_binds(
                stop.get('document_transition'), active, end):
            raise ValueError('Archived document transition does not bind the observed terminal view')
    if final:
        if (end_index == stop['view'] or not exact_count(end.get('field_count'), 0)
                or not exact_count(end.get('wall_count'), 0)):
            raise ValueError('The terminal review page has editable fields, walls or missing evidence')
    else:
        entry = end.get('independent_entry')
        barriers = entry.get('barriers') if isinstance(entry, dict) else None
        if (not isinstance(barriers, list) or any(not isinstance(item, str) for item in barriers)
                or sorted(barriers) != sorted(terminal['barriers'])
                or not exact_count(entry.get('barrier_count'), len(barriers))
                or (bool(barriers) and entry.get('blocked') is not True)):
            raise ValueError('Observed manual barriers differ from declared evidence')

    expected = {control_key(field['control'], 5): field for field in fields}
    grouped = [set() for _ in workflow['sections']]
    inventories = {}
    section = 1
    for index in range(1 if mixed else scope, stop['view'] + 1):
        view = view_at(index)
        ordinal = view.get('section')
        if (not exact_count(view.get('scope_view'), 1 if mixed and index == 1 else scope) or type(ordinal) is not int
                or ordinal not in (section, section + 1) or ordinal > len(grouped)
                or not image_bound(view, root)):
            raise ValueError('Invalid ordered native section or screenshot')
        section = ordinal
        inventory = view.get('fields')
        if (not isinstance(inventory, list) or len(inventory) > 128
                or not exact_count(view.get('field_count'), len(inventory))
                or not exact_count(view.get('omitted_fields'), 0)
                or not exact_count(view.get('omitted_walls'), 0)):
            raise ValueError('Incomplete section inventory')
        if mixed and index > scope and (view.get('kind') != 'frame'
                or check_child_owner(view_at(1), view, inventory) != owner):
            raise ValueError('Changed embedded owner or document during mixed entry')
        observed = set()
        for row in inventory:
            if not isinstance(row, dict):
                raise ValueError('Invalid section control evidence')
            field = expected.get(control_key(row.get('control'), 5))
            if (field is None or row.get('label') != field['label'] or row.get('label_truncated') is not False
                    or row.get('required') is not field['required'] or row.get('kind') != field['kind']
                    or field['id'] in observed):
                raise ValueError('Section control differs from declared label, type or requiredness')
            observed.add(field['id'])
        inventories[index] = observed
        grouped[ordinal - 1].update(observed)
    if mixed:
        verified = {control_key(entry.get('control'), 5) for entry in rehearsal['fields']
                    if exact_count(entry.get('view'), 1) and entry.get('status') == 'visually_matched'
                    and entry.get('native_verified') is True}
        if any(row['required'] and control_key(row['control'], 5) not in verified for row in view_at(1)['fields']):
            raise ValueError('Missing verified required parent entry')
    if section != len(grouped) or grouped != [set(items) for items in workflow['sections']]:
        raise ValueError('Native sections differ from the declared order or control inventory')

    ordinal, previous_view = 1, scope - 1
    for step in steps[:-1]:
        source = view_at(step.get('view'))
        status = step.get('status')
        if status == 'advanced':
            if mixed and not exact_count(step.get('rechecked_parent_view'), 1):
                raise ValueError('Missing parent recheck during embedded navigation')
            destination, next_ordinal = step.get('to'), ordinal + 1
        elif status == 'conditional_reinspection':
            destination, next_ordinal = step.get('next_view'), ordinal
        else:
            raise ValueError('Unexpected transition in the saved journey')
        landed = view_at(destination)
        if (step['view'] <= previous_view or destination != step['view'] + 1 or destination > stop['view']
                or source.get('scope_view') != scope or landed.get('scope_view') != scope
                or source.get('section') != ordinal or landed.get('section') != next_ordinal):
            raise ValueError('Native transitions do not prove the declared section order')
        previous_document = source.get('document_url_sha256')
        next_document = landed.get('document_url_sha256')
        if mixed:
            if step['view'] != previous_view + 1:
                raise ValueError('Missing embedded transition')
            check_mixed_transition(source, landed, step)
        elif previous_document != next_document or 'document_transition' in step:
            if status != 'advanced' or not archived_transition_binds(
                    step.get('document_transition'), source, landed):
                raise ValueError('Archived document transition does not bind the observed sections')
        ordinal, previous_view = next_ordinal, step['view']
    if ordinal != section or stop['view'] <= previous_view or (mixed and stop['view'] != previous_view + 1):
        raise ValueError('Missing native section progression')
    if 'conditional_steps' in workflow:
        check_conditional_steps(workflow['conditional_steps'], steps[:-1], views,
                                inventories, rehearsal['fields'], expected)
    for entry in rehearsal['fields']:
        if entry.get('status') == 'before_entry_review_required':
            continue
        field = expected.get(control_key(entry.get('control'), 5))
        index = entry.get('view')
        if field is None or type(index) is not int or field['id'] not in inventories.get(index, ()):
            raise ValueError('Entered control is absent from its observed view')
    return end


def check_final_rows(terminal, fields, entries, view, root):
    """Verify all declared final-review rows against exact native, visual and entered-control evidence.

    Args:
        terminal: Frozen final-review truth.
        fields: Frozen field descriptors.
        entries: Observed entered controls.
        view: Matching final-review observation.
        root: Owned screenshot evidence root.

    Returns:
        None when the complete declared final-review evidence matches.

    Raises:
        ValueError: Row, attachment or visual evidence is incomplete or differs.
    """
    expected = {summary_key(row['key']): row for row in terminal['rows']}
    file_fields = {field['id']: field['expected']['sha256'] for field in fields
                   if field['kind'] == 'file' and field['answerability'] == 'answerable'}
    summary = view.get('final_summary')
    visual = summary.get('visual') if isinstance(summary, dict) else None
    if (not isinstance(summary, dict) or summary.get('native_revalidated') is not True
            or summary.get('native_incomplete') is not False
            or not isinstance(visual, dict) or visual.get('phase') != 'final_review'
            or any(not exact_count(summary.get(name), 0) for name in ('extra_native_count', 'extra_visual_count'))
            or not exact_count(summary.get('expected_count'), len(expected))):
        raise ValueError('Incomplete final native and visual review')
    native = summary.get('native_rows')
    comparisons = summary.get('comparisons')
    if (not isinstance(native, list) or not isinstance(comparisons, list)
            or len(native) != len(expected) or len(comparisons) != len(expected)):
        raise ValueError('Final review row count differs from declared truth')
    seen = set()
    for row in native:
        answer = row.get('answer', {}) if isinstance(row, dict) else {}
        key = summary_key(answer.get('key')) if isinstance(answer, dict) else None
        if key not in expected or key in seen or answer.get('value') != expected[key]['value']:
            raise ValueError('Final native row differs from the independent expected value')
        seen.add(key)
    by_control = {control_key(field['control'], 5): field['id'] for field in fields}
    entry_fields = {}
    for entry in entries:
        if entry.get('status') == 'visually_matched':
            key = summary_key(entry.get('summary_key'))
            if key in entry_fields:
                raise ValueError('Duplicate entered summary identity')
            entry_fields[key] = by_control.get(control_key(entry.get('control'), 5))
    seen.clear()
    for row in comparisons:
        key = summary_key(row.get('key')) if isinstance(row, dict) else None
        if key not in expected or key in seen or entry_fields.get(key) != expected[key]['field']:
            raise ValueError('Final review row is missing its exact entered control')
        seen.add(key)
        field = expected[key]['field']
        if field in file_fields:
            retained = row.get('attachment')
            if not isinstance(retained, dict) or retained.get('status') != 'retained' or retained.get('sha256') != file_fields[field]:
                raise ValueError('Final attachment contents did not match the independent expected digest')
        if row.get('status') != 'matched':
            raise ValueError('A final review answer lacks matched visual evidence')
    if (view.get('final_review') is not True or summary.get('status') != 'answers_verified'
            or not exact_count(summary.get('matched_count'), len(expected))
            or not exact_count(summary.get('attachment_matched_count'), len(file_fields))):
        raise ValueError('Final review did not verify the complete packet')
    check_final_transcriptions(summary, root)


def check_compact_review(view, root, consume):
    """Require two distinct original and compact image reads with consistent phase."""
    summary = view['final_summary']
    document = summary.get('document_image')
    copy = summary.get('reading_image')
    if (view.get('kind') != 'page' or view.get('review_observation') is not True
            or summary.get('scope') != 'offline_saved_summary' or 'overview_image' in summary
            or summary.get('document_phase') != {'phase': 'final_review'}
            or not isinstance(summary.get('visual'), dict) or summary['visual'].get('phase') != 'final_review'
            or not isinstance(document, dict) or document.get('scope') != 'scrolling_root'
            or not isinstance(copy, dict) or copy.get('layout') != 'white_gap_v1'
            or copy.get('source_sha256') != view.get('sha256') or copy.get('image') == view.get('image')):
        raise ValueError('Unbound compact review or conflicting phase')
    source, data = retained_image(view, root), retained_image(copy, root)
    width, height = grouped_png_size(source)
    if not exact_count(document.get('width'), width) or not exact_count(document.get('height'), height):
        raise ValueError('Unexpected original document size')
    verify_compact_pixels(source, data)
    consume(view, source)
    consume(copy, data)


def check_final_transcriptions(summary, root):
    """Verify final image receipts and raw observations after grading native answer values."""
    native = summary.get('native_rows')
    visual = summary.get('visual')
    if (not isinstance(native, list) or not native or not isinstance(visual, dict)
            or visual.get('phase') != 'final_review'):
        raise ValueError('Missing final native or visual rows')
    for row in native:
        answer = row.get('answer') if isinstance(row, dict) else None
        if not isinstance(answer, dict) or not bounded_value(answer.get('value')):
            raise ValueError('Malformed final native answer')
        summary_key(answer.get('key'))
    details = summary.get('detail_reads', [])
    if (not isinstance(details, list) or len(details) > 128
            or any(not isinstance(detail, dict) or not isinstance(detail.get('images'), list)
                   or len(detail['images']) > 16
                   or any(not isinstance(image, dict) or not image_bound(image, root) for image in detail['images'])
                   for detail in details)):
        raise ValueError('Final review detail screenshot did not match its receipt')
    check_heading_reuse(details, native)
    check_visual_rows(visual, details, native)


def visual_row_key(sections, label):
    """Apply the renderer's whitespace and case rules to captions only."""
    if not isinstance(sections, list) or len(sections) > 16:
        raise ValueError('Invalid visual section path')
    parts = [*sections, label]
    if any(not bounded_value(part) or not part.strip() or len(part.encode('utf-8')) > 1000
           for part in parts):
        raise ValueError('Invalid visual caption')
    return tuple(' '.join(part.split()).lower() for part in parts)


def visual_observation(item):
    """Decode a raw observation without substituting native text for visual evidence."""
    if (not isinstance(item, dict) or set(item) != {'sections', 'label', 'visible_value'}
            or not bounded_value(item['visible_value'])
            or len(item['visible_value'].encode('utf-8')) > 1000):
        raise ValueError('Malformed final visual observation')
    return visual_row_key(item['sections'], item['label']), item['visible_value']


def check_visual_rows(visual, details, native):
    """Reconstruct the readback from retained model outputs and independently checked rows."""
    observations = visual.get('observations')
    if (set(visual) != {'phase', 'observations'} or not isinstance(observations, list)
            or len(observations) > 20):
        raise ValueError('Missing or invalid final overview observations')
    required = {}
    offscreen = set()
    for row in native:
        answer = row['answer']
        key = visual_row_key(**answer['key'])
        if key in required or type(row.get('in_image')) is not bool:
            raise ValueError('Ambiguous native visual identity or missing viewport evidence')
        required[key] = answer['value']
        if not row['in_image']:
            offscreen.add(key)
    overview = set()
    for item in observations:
        key, value = visual_observation(item)
        if key in overview or required.get(key) != value:
            raise ValueError('Duplicate, unexpected or contradictory visual overview row')
        overview.add(key)
    focused = set()
    for detail in details:
        key = visual_row_key(**detail['key'])
        images = detail['images']
        raw = detail.get('visual')
        if (len(key) > 1 and len(images) == 1 and 'capture_mode' not in images[0]
                and 'viewport' not in images[0]):
            raise ValueError('Legacy combined crop lacks separate heading evidence')
        if (detail.get('status') != 'bound_observation' or not images
                or len(images) != len(key) or images[-1].get('part') != 'answer'
                or not isinstance(raw, dict) or set(raw) != {'observations'}
                or not isinstance(raw['observations'], list) or len(raw['observations']) != 1):
            raise ValueError('Incomplete final detail observation')
        headings = []
        for image in images[:-1]:
            read = image.get('visual')
            if image.get('part') != 'heading' or not isinstance(read, dict) or set(read) != {'heading'}:
                raise ValueError('Missing final heading transcription')
            headings.append(read['heading'])
        item = raw['observations'][0]
        visual_observation(item)
        combined = dict(item, sections=headings)
        if (item['sections'] or visual_observation(combined) != (key, required[key])
                or (headings and detail.get('combined_observations') != [combined])
                or (not headings and 'combined_observations' in detail)):
            raise ValueError('Final visual detail contradicts the expected row')
        focused.add(key)
    if not offscreen <= focused or required.keys() != overview | focused:
        raise ValueError('Final answer lacks a visible transcription')


def check_heading_reuse(details, native):
    """Verify reused reads against the first independently read heading in this summary."""
    originals = {}
    seen = set()
    for detail in details:
        row = detail.get('row')
        images = detail['images']
        if (type(row) is not int or not 1 <= row <= len(native) or row in seen
                or detail.get('key') != native[row - 1]['answer']['key']):
            raise ValueError('Invalid final review detail row')
        seen.add(row)
        path = detail['key']['sections']
        for index, image in enumerate(images):
            reused = 'reused_from_row' in image
            if (index >= len(path) or image.get('part') != 'heading'
                    or image.get('visual') != {'heading': path[index]}
                    or not all(k in image for k in ('capture_mode', 'clip', 'viewport'))):
                if reused:
                    raise ValueError('Invalid reused heading evidence')
                continue
            binding = (path[:index + 1], image['sha256'], image['capture_mode'],
                       image['clip'], image['viewport'])
            if reused:
                source = image['reused_from_row']
                if (type(source) is not int or source >= row
                        or originals.get((source, index)) != binding):
                    raise ValueError('Reused heading differs from original evidence')
            else:
                originals[row, index] = binding
