"""Qualify drafts, templates and form vision through the owned native model."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
from muse_profile import CONTEXT, MODEL, WORKER_GIB, installed_directory, qualification_budget
from owned_process import available_physical_bytes, physical_reserve_bytes
from native_qualification_profile import NativeQualificationProfile, add_profile_arguments, select_profile
from qualify_history_ui import RamSamples
from qualify_private_rehearsal import digest, source_snapshot
from qualify_rehearsal import inventory, run_with_private_scratch, test_denominator
from recorded_frame_vision import recorded_frame_vision

REPO = Path(__file__).resolve().parent.parent
CROSS_SITE_CONTACTS = ('contact-sections', 'contact-regions', 'contact-similar', 'contact-fr')
SUITES = {
    'rocm-device': (
        'verified_rocm_candidate_enumerates_its_kernel_target',
        'ROCm device evidence',
        'Owned device enumeration through the exact reviewed ROCm bundle without a model load',
    ),
    'history-advice': (
        'native_history_api_preserves_checked_records_and_cancellation',
        'History advice evidence',
        'Checked employment and education suggestions through isolated browser and application routes',
    ),
    'preparation': (
        'shared_muse_preparation_survives_disconnected_client',
        'Shared preparation',
        'Two confirmed listings, one shared CV and letter order, disconnected client and encrypted reopen',
    ),
    'history-drafts': (
        'resource_gated_history_backed_document_drafts',
        'History document evidence',
        'Fictional checked history to CV and cover-letter drafts',
    ),
    'grounded-answers': (
        'native_runtime_prepares_grounded_answers_and_refuses_unsupported_experience',
        'Grounded answer evidence',
        'Fictional supported, unsupported and adversarial answer requests',
    ),
    'form-mapping-grammar': (
        'native_model_keeps_guarded_form_mapping_grammar',
        'Form mapping grammar evidence',
        'Fictional applicant and referee controls with native schema and lesson verification',
    ),
    'template-planning': (
        'native_model_uses_requirements_late_in_the_listing',
        'Template planning evidence',
        'Fictional DOCX with a requirement late in the job listing',
    ),
    'recorded-frame-vision': (
        'native_runtime_transcribes_recorded_frames',
        'Recorded vision evidence',
        'Blind readback of fictional frame images and scoped focused recovery',
    ),
    'rendered-form-vision': (
        'native_runtime_verifies_rendered_form_values',
        'Rendered form vision evidence',
        'Blind readback and native verification of fictional rendered forms',
    ),
    'literal-vision': (
        'compares_literal_and_deliberative_readback',
        'Literal vision evidence',
        'Repeated blind readback of frozen fictional control images',
    ),
    'paired-image-vision': (
        'native_runtime_reads_ordered_image_pair',
        'Paired image evidence',
        'Blind label readback on two ordered fictional captures',
    ),
}


def strata_profile(args, parser):
    """Bind the explicit Strata task to the isolated browser suite."""
    if (args.suite not in ('rendered-form-vision', 'history-advice', 'preparation')
            or args.rocm_candidate or args.vulkan_device_local or args.embedded_mtp):
        parser.error('--strata requires rendered-form-vision, history-advice or preparation without GGUF profile options')
    history = args.suite == 'history-advice'
    env = {'WAYPOINT_PDF_PYTHON': sys.executable}
    if args.suite == 'preparation':
        env.update(WAYPOINT_FIT_TEST_ISOLATED='1', WAYPOINT_STRATA_SHARED_ONLY='1')
    else:
        env['SJS_STRATA_HISTORY' if history else 'SJS_STRATA_VISION'] = '1'
    try:
        env['SJS_STRATA_INSTALL'] = installed_directory()
    except ValueError as error:
        parser.error(str(error))
    expected = {
        'engine': 'Strata', 'backend': 'HIP', 'context_tokens': CONTEXT, 'model': MODEL, 'admission_limit': 3,
        'reasoning_effort': 'xhigh', 'stopped': True,
    }
    if args.suite == 'rendered-form-vision' and not args.cancel_rescan:
        expected['vision_device'] = 'cpu'
    return NativeQualificationProfile(env, expected, None)


def verify_closeup_runtimes(profile, planner, rows):
    """Bind the text plan and both projected images to one monitored Strata pack."""
    if len(rows) != 2 or any(row['reply']['visual_review'].get('presence_assisted') is not True for row in rows):
        raise RuntimeError('Missing focused observations')
    verify_visual_chain(profile, planner, [row['reply']['visual_review'] for row in rows])


def verify_planner(profile, planner):
    """Check the text planning request even when entry and visual review must not run."""
    common = {key: value for key, value in profile.expected.items() if key != 'vision_device'}
    NativeQualificationProfile({}, common, None).verify_runtime(planner)
    requests = planner.get('requests')
    if (planner.get('verified_completions') != 1
            or not isinstance(requests, list) or len(requests) != 1
            or requests[0].get('task') != 'form_mapping'):
        raise RuntimeError('Missing workspace contact planning evidence')


def verify_visual_chain(profile, planner, reviews):
    """Verify each image independently of the text-only planning request."""
    verify_planner(profile, planner)
    if not reviews:
        raise RuntimeError('Missing visual evidence')
    for result in reviews:
        visual = result['inference']
        profile.verify_runtime(visual)
        if (visual.get('verified_completions') != 1
                or not 1 <= visual.get('image_tokens', 0) <= 1024
                or any(not planner.get(key) or planner[key] != visual.get(key)
                       for key in ('engine_sha256', 'weights_sha256', 'draft_sha256', 'tokenizer_sha256'))):
            raise RuntimeError('Incomplete focused image or inconsistent model pack')


def verify_live_workspace(profile, result, key, swap=None, *, stopped=False, worker_exit=False):
    """Match UI actions and each native capture against the frozen fictional selection."""
    ui = result['ui']
    rows = ui['captures']
    selectors = [entry[0] for entry in key['applicant']]
    reviews = len(key['addition']['reviews']) if 'reviews' in key.get('addition', {}) else 1 + int('addition' in key)
    if worker_exit and (len(rows) != 2 or ui.get('worker_exit_verified') is not True
                        or ui['rendered'].get('workerExitReopened') is not True
                        or ui['rendered']['stops'] != 0 or ui['rendered']['visualStarts'] != 2
                        or not ui.get('admitted_detail') or ui['admitted_detail'] != ui['running_detail']
                        or rows[1]['target_selector'] != selectors[0] or rows[1]['status'] != 'failed'
                        or rows[1]['record_saved'] is not True or 'visual_review' in rows[1]
                        or rows[1]['error'] != 'Strata response missing or incomplete'):
        raise RuntimeError('Missing proof of worker exit and a single failed reading')
    if stopped and (len(rows) != 2 or ui['rendered'].get('stoppedAndReopened') is not True
                    or ui['rendered']['stops'] != 1 or ui['rendered']['visualStarts'] != 2
                    or rows[1]['target_selector'] != selectors[0]
                    or not ui.get('stop_task') or ui['stop_task'] != ui['running_detail']):
        raise RuntimeError('Missing proof of one stopped close-up and no retry')
    if (not 1 <= len(rows) <= len(selectors)+1 or sorted(ui['completed_selectors']) != sorted(selectors)
            or ui['rendered']['settled'] is not True or ui['rendered']['filled'] != reviews
            or ui['rendered']['followups'] != len(rows) - 1
            or ui['rendered']['matches'] != (0 if swap or worker_exit else len(rows) - 1)
            or ui['rendered']['pageMatches'] + ui['rendered']['matches'] != (0 if swap or worker_exit else len(selectors) - int(stopped))
            or bool(ui.get('swapped')) != bool(swap)
            or bool(ui.get('control_replaced')) != (swap == 'control')
            or len({row['target_selector'] for row in rows}) != len(rows)
            or result['non_read_requests'] != {'Ok': 0} or result['browser_close'] != {'Ok': None}):
        raise RuntimeError('Incomplete rendered workspace evidence')
    if swap and (ui['rendered'].get('identityStop') is not True
                 or len(rows) != (2 if swap == 'contact-regions' else 1)
                 or rows[-1]['form_identity_status'] != 'changed'
                 or not re.fullmatch('[a-f0-9]{64}', ui['viewport_hash'])):
        raise RuntimeError('Missing workspace stop after form change')
    if worker_exit:
        rows = rows[:-1]
    verify_visual_chain(profile, result['mapping']['runtime'], [row['visual_review'] for row in rows])
    if (rows[0]['target_selector'] is not None or any(row['target_selector'] not in selectors
            or row['visual_review'].get('presence_assisted') is not True for row in rows[1:])):
        raise RuntimeError('Wrong workspace review target')


def verify_career_refusal(native, result, *, during=False):
    """Check the rendered refusal and both original browser Base64 image digests."""
    ui = result['ui']
    if (ui['captures'] or ui.get('career_refused') is not True
            or ui['rendered'].get('careerStop') is not True
            or result['non_read_requests'] != {'Ok': 0}
            or result['browser_close'] != {'Ok': None}):
        raise RuntimeError('Missing proof of native career replacement and refusal')
    if during:
        if (ui['rendered'].get('preservedEdit') is not True or ui.get('during_generation') is not True
                or ui['rendered']['filled'] != 0 or ui.get('history_answers')
                or (ui.get('history') and ui['rendered'].get('reinspected') is not True)):
            raise RuntimeError('Missing proof of rejection during generation')
    elif ui['rendered']['conflict'] != 'form_changed':
        raise RuntimeError('Missing fill refusal')
    for stage in ('before', 'after'):
        png = (native / 'ui' / f'{stage}-swap.png').read_bytes()
        if hashlib.sha256(base64.b64encode(png)).hexdigest() != ui['career_viewport_hash']:
            raise RuntimeError(f'Employment row image mismatch {stage} replacement')


def verify_career_reinspection(profile, result):
    """Require one renewed, independently verified mapping after the stale response."""
    ui = result['ui']
    if (ui['rendered'].get('reinspected') is not True or ui['rendered']['rescans'] != 1
            or ui.get('implicit_selection_refused') is not True
            or ui['wrong_stop_refused'] is not True or ui['rescan'] == ui['inspection']
            or not ui['expanded_session'] or ui['expanded_session'] == ui['session']):
        raise RuntimeError('Missing fresh career reinspection')
    renewed = ui['expanded_mapping']
    verify_planner(profile, renewed['runtime'])
    if renewed['applicant_matches'] is not True or renewed['referee_held'] is not True:
        raise RuntimeError('Reinspection lost candidate ownership')
    original = result['mapping']['fields']
    changed = []
    for old, new in zip(original, renewed['fields'], strict=True):
        if old != new:
            prior, = old['context']['sections']
            current, = new['context']['sections']
            expected = dict(old, context=dict(old['context'], sections=[dict(prior, id=current['id'])]))
            if expected != new or not current['id'] or current['id'] == prior['id']:
                raise RuntimeError('Unexpected career schema change')
            changed.append((old['selector'], prior['id'], current['id']))
    if ({row[0] for row in changed} != {'#c1', '#c5'} or len(changed) != 2
            or changed[0][1:] != changed[1][1:]):
        raise RuntimeError('Expected exactly one replaced employment section')


def verify_career(profile, ui, key, *, replaced=False):
    """Compare review, selected values and source links independently of row order."""
    history = ui['history']
    runtime = history['inference']
    expected = {k: v for k, v in profile.expected.items() if k != 'vision_device'}
    NativeQualificationProfile({}, expected, None).verify_runtime(runtime)
    sources = key['sources']
    if ui['rendered'].get('reinspected'):
        if (not ui.get('retired_history_task') or not ui.get('history_task')
                or ui['history_task'] == ui['retired_history_task']):
            raise RuntimeError('No fresh history task after inspection')
        # This fixture has distinct, fully qualified labels. The workspace
        # editor must still carry the exact source after copying suggestions.
        labels = {label: selector for selector, label, _ in key['applicant'] if selector in sources}
        if len(labels) != len(sources):
            raise RuntimeError('Ambiguous career editor labels')
        answers = [dict(row, selector=labels[row['label']]) for row in ui['rendered']['editorLinks']]
    else:
        answers = ui['history_answers']
    if (ui['rendered'].get('historyReviewed') is not True or ui['history_rechecked'] is not True
            or history['manual_review'] or history['cancelled'] or history['complete'] is not True
            or runtime['invalid_completions'] or runtime['verified_completions'] < 2
            or not {'history_form_mapping', 'history_form_answer_check'}.issubset(
                row['schema'] for row in runtime['requests'])
            or len(answers) != len(sources) or len(history['proposals']) != len(sources)):
        raise RuntimeError('Incomplete career review')
    proposals = {p['selector']: p for p in history['proposals']}
    selected = {row['selector']: row for row in answers}
    if set(selected) != set(sources) or set(proposals) != set(sources):
        raise RuntimeError('Missing or duplicated career source')
    for selector, (entry, component) in sources.items():
        proposal = proposals[selector]
        answer = selected[selector]
        if (proposal['entry_id'] != entry or proposal['component'] != component
                or proposal['semantic_check']['status'] != 'supported'
                or proposal['value'] != {'text': answer['value']}
                or not re.fullmatch('[a-f0-9]{64}', proposal.get('review_sha256', ''))
                or answer['history_source'] != {'entry_id': entry, 'component': component,
                                                 'source_sha256': proposal['source_sha256'],
                                                 'review_sha256': proposal['review_sha256']}):
            raise RuntimeError('A reviewed career component changed')
    if replaced:
        return
    negative = ui['wrong_start_year']['comparisons'][0]
    if (negative['status'] != 'differs_from_transcription'
            or [negative['label'], negative['expected']] != key['counterexample']):
        raise RuntimeError('An incorrect year passed review')


def verify_residence(plan, ui, key):
    """Distinguish a withheld residence from a missing proposal and check a wrong postal code."""
    target, wrong = key['counterexample']
    negative = ui['wrong_postal_code']['comparisons']
    if (sorted(plan['review_selectors']) != sorted(key['untouched'])
            or len(negative) != 1 or negative[0]['label'] != target or negative[0]['expected'] != wrong
            or negative[0]['status'] != 'differs_from_transcription'
            or not any(label == target and value != wrong for _, label, value in key['applicant'])):
        raise RuntimeError('Unverified residence hold or incorrect postal code accepted')


def read_rescan_key(path):
    """Derive each approved selection solely from the frozen review key."""
    truth = json.loads(path.read_bytes())
    if 'reviews' in truth:
        initial, middle, last = truth['reviews']
        truth.update(initial_edits=initial['enter'], initial_visible=initial['visible'],
                     initial_proposals=initial['enter'], middle_visible=middle['visible'],
                     middle_proposals=middle['enter'], expanded_visible=last['visible'],
                     expanded_proposals=last['retain'] + last['enter'],
                     retained=last['retain'], second_edits_after_new_review=last['enter'],
                     labels={'#r7': 'Previous residence — City', '#r3': 'Previous residence — Postal code',
                             '#r4': 'Current residence — Country', '#r9': 'Current residence — City',
                             '#r6': 'Current residence — Postal code'})
    return truth


def verify_rescan(profile, result, key, *, stopped, change=None, recovered=False):
    """Require the rendered transition to bind every review to a fresh session."""
    truth, ui = key['addition'], result['ui']
    rendered = ui['rendered']
    verify_planner(profile, result['mapping']['runtime'])
    progressive = 'reviews' in truth
    if progressive and (rendered['width'], rendered['height']) != (390, 844):
        raise RuntimeError('Expected narrow workspace')
    rescans = 2 if progressive and not stopped and change not in ('replace', 'remove') else 1
    if (rendered['conflict'] != 'questions_added' or rendered['rescans'] != rescans
            or rendered['settled'] is not True or rendered['cancels'] != int(stopped)
            or ui['initial_edits'] != truth['initial_edits'] or ui['wrong_stop_refused'] is not True
            or not ui['rescan'] or ui['rescan'] == ui['inspection']
            or bool(ui.get('stop_verified')) != stopped
            or result['non_read_requests'] != {'Ok': 0} or result['browser_close'] != {'Ok': None}):
        raise RuntimeError('Missing automatic rescan or inconsistent owner')
    if bool(ui.get('recovery')) != recovered:
        raise RuntimeError('Missing or unexpected manual reinspection')
    if recovered:
        retired = ui['recovery']
        tasks = [ui['inspection'], retired['task'], ui['middle_rescan'], ui['rescan']]
        sessions = [ui['session'], retired['session'], ui['middle_session'], ui['expanded_session']]
        if (not progressive or retired['step'] != 1 or retired['change'] != 'replace'
                or not retired['before'] or retired['before'] != retired['after']
                or retired['applicant_matches'] is not True or retired['referee_held'] is not True
                or rendered['blockedAt'] != 1 or rendered['reselected'] is not True
                or rendered['filled'] != 3 or ui['implicit_selection_refused'] is not True
                or not all(tasks + sessions) or len(set(tasks)) != 4 or len(set(sessions)) != 4):
            raise RuntimeError('Unverified rescan recovery or reused approval')
        verify_planner(profile, retired['runtime'])
    if bool(ui.get('invalidated')) != bool(change):
        raise RuntimeError('Unexpected redraw outcome')
    if change:
        pending = ui['invalidated']
        if (not progressive or pending['change'] != change or pending['step'] != rescans
                or (pending['before'] == pending['after']) != (rescans == 1)
                or pending['applicant_matches'] is not True or pending['referee_held'] is not True
                or rendered['filled'] != rescans or rendered['blockedAt'] != rescans
                or rendered['visualStarts'] != 0 or ui['captures'] or ui.get('expanded_mapping')
                or ui['expanded_session'] == ui['session']):
            raise RuntimeError('A changed form retained a proposal or missed its stop')
        verify_planner(profile, pending['runtime'])
        if rescans == 2:
            verify_planner(profile, ui['middle_mapping']['runtime'])
            if (ui['middle_edits'] != truth['middle_proposals']
                    or len({ui['inspection'], ui['middle_rescan'], ui['rescan']}) != 3
                    or len({ui['session'], ui['middle_session'], ui['expanded_session']}) != 3):
                raise RuntimeError('Missing prior city-only approval')
        return
    if stopped:
        if (rendered['filled'] != 1 or rendered['cancelledReopened'] is not True
                or rendered['visualStarts'] != 0 or ui['captures'] or ui.get('expanded_session')
                or ui['scratch_removed'] is not True or ui['cancel_requested'] is not True):
            raise RuntimeError('Unexpected recovery after cancelling the rescan')
        return
    if progressive:
        middle = ui['middle_mapping']
        verify_visual_chain(profile, middle['runtime'], [ui['captures'][0]['visual_review']])
        if (middle['applicant_matches'] is not True or middle['referee_held'] is not True
                or ui['middle_edits'] != truth['middle_proposals']
                or len({ui['inspection'], ui['middle_rescan'], ui['rescan']}) != 3
                or len({ui['session'], ui['middle_session'], ui['expanded_session']}) != 3):
            raise RuntimeError('Missing independent city-only approval')
    negative = ui['wrong_postal_code' if progressive else 'wrong_email']['comparisons'][0]
    expanded = ui['expanded_mapping']
    verify_planner(profile, expanded['runtime'])
    if (expanded['applicant_matches'] is not True or expanded['referee_held'] is not True
            or ui['expanded_session'] == ui['session'] or not ui['expanded_session']
            or any(expanded['runtime'][k] != result['mapping']['runtime'][k]
                   for k in ('engine_sha256', 'weights_sha256', 'draft_sha256', 'tokenizer_sha256'))
            or rendered['expanded'] is not True or negative['status'] != 'differs_from_transcription'):
        raise RuntimeError('Missing independent new review or wrong answer accepted')
    verify_live_workspace(profile, result, key)


def verify_rescan_guards(native, ui):
    """Check the isolated preflight records separately from the model's real review."""
    original = (native / 'before-remount.png').read_bytes()
    if not original.startswith(b'\x89PNG\r\n\x1a\n') or original != (native / 'after-remount.png').read_bytes():
        raise RuntimeError('The remounted field did not preserve its pixels')
    for scenario, reason in [('remount', 'navigation_invalidated'), ('earlier-answer', 'rescan_invalidated')]:
        probe = ui['rescan_guards'][scenario]
        journal, = (native / scenario / 'application-records').glob('*/events.jsonl')
        rows = [json.loads(line) for line in journal.read_bytes().splitlines()]
        relevant = {'fields_requested', 'fill_incomplete', 'fields_filled', 'navigation_invalidated',
                    'navigation_mapping', 'fill_commands_verified', 'rescan_invalidated', 'capture_incomplete'}
        actions = [row for row in rows if row['type'] in relevant]
        if ([row['type'] for row in actions] != ['fields_requested', 'fill_incomplete', reason]
                or probe != {'event': reason, 'task': actions[-1]['task_id']}
                or not re.fullmatch('[a-f0-9]{32}', probe['task'])
                or [row['selector'] for row in actions[1]['completed_commands']] != ['#p8']
                or actions[1]['completed_commands'][0]['verified'] is not True):
            raise RuntimeError('Unexpected edit, stale publication or missing invalidation')


def verify_rescan_archive(read, folder, events, ui, truth):
    """Check all requested, entered and retained answers against the precommitted fixture."""
    stopped = ui.get('stop_verified') is True
    first = ['fields_inspected', 'page_inspected', 'fields_requested', 'fill_incomplete']
    second = ['fields_inspected', 'page_inspected', 'navigation_mapping', 'fields_requested',
              'fill_commands_verified', 'fields_filled']
    invalidated = ui.get('invalidated')
    relevant = set(first + second + ['review_interrupted', 'visual_capture', 'navigation_invalidated'])
    stages = [e for e in events if e['type'] in relevant]
    middle = second[:4] + ['fill_incomplete'] if 'reviews' in truth else []
    expected = first + (['review_interrupted'] if stopped else middle + second + ['visual_capture'] * len(ui['captures']))
    recovery = ui.get('recovery')
    if recovery:
        if not middle or invalidated or stopped:
            raise RuntimeError('Incompatible interruption and recovery evidence')
        expected[4:4] = second[:2] + ['navigation_invalidated']
    if invalidated:
        if invalidated['step'] == 1:
            middle = []
        expected = first + middle + second[:2] + ['navigation_invalidated']
    if [e['type'] for e in stages] != expected:
        raise RuntimeError('Incorrect sequence of reviewed edits and rescans')
    seen = set()

    def batch(stage, fields, page, request, outcome):
        names = {fields['answer_file'], request['answer_file'], outcome['outcome_file']}
        if (len(names) != 3 or names & seen or outcome['answer_file'] != request['answer_file']
                or any(not re.fullmatch(r'answers/[^/]+[.]json', name) for name in names)):
            raise RuntimeError('Answer file was missing, reused or misbound')
        seen.update(names)
        observed = json.loads(read(fields['answer_file']))
        required = json.loads(read(request['answer_file']))
        saved = json.loads(read(outcome['outcome_file']))
        commands = saved['completed_commands']
        image = read(page['screenshot'])
        picture = ui['inspection_image' if stage == 'initial' else stage + '_image']
        proposals = truth[stage + '_proposals']
        edits = truth['second_edits_after_new_review'] if stage == 'expanded' else truth.get(stage + '_edits', proposals)
        retained = truth['retained'] if stage == 'expanded' else []
        if (observed['type'] != fields['type'] or required['type'] != request['type']
                or saved['type'] != outcome['type'] or saved['answer_file'] != request['answer_file']
                or [row['selector'] for row in observed['fields']] != truth[stage + '_visible']
                or any(row['question'] != truth['labels'][row['selector']] for row in observed['fields'])
                or not image.startswith(b'\x89PNG\r\n\x1a\n')
                or hashlib.sha256(base64.b64encode(image)).hexdigest() != picture
                or required['answers'] != request['answers'] or commands != outcome['completed_commands']
                or [a['field_selector'] for a in required['answers']] != proposals
                or any(a['value'] != {'text': truth['profile'][truth['profile_keys'][a['field_selector']]]}
                       for a in required['answers'])
                or [c['selector'] for c in commands if not c.get('already_matching')] != edits
                or [c['selector'] for c in commands if c.get('already_matching')] != retained
                or any(c['verified'] is not True or c['label'] != truth['labels'][c['selector']] for c in commands)):
            raise RuntimeError('Archived questions, proposals, edits or retained values differ from truth')

    def rejected(fields, page, refusal, step, task, digest):
        name = fields['answer_file']
        stage = 'middle' if step == 1 else 'expanded'
        if name in seen or not re.fullmatch(r'answers/[^/]+[.]json', name):
            raise RuntimeError('Stale inspection is missing or reuses another batch')
        seen.add(name)
        observed = json.loads(read(name))
        image = read(page['screenshot'])
        if (refusal['task_id'] != task or observed['type'] != 'fields_inspected'
                or [row['selector'] for row in observed['fields']] != truth[stage + '_visible']
                or not image.startswith(b'\x89PNG\r\n\x1a\n')
                or hashlib.sha256(base64.b64encode(image)).hexdigest() != digest):
            raise RuntimeError('Invalidation lacks the final observation or exact rescan')

    batch('initial', *stages[:4])
    if recovery:
        rejected(*stages[4:7], 1, recovery['task'], recovery['image'])
        stages = stages[:4] + stages[7:]
    if stopped:
        if stages[4] != ui['interruption'] or stages[4]['browser_closed'] is not True:
            raise RuntimeError('Missing archived interruption')
    else:
        if middle:
            batch('middle', stages[4], stages[5], stages[7], stages[8])
            if (stages[6]['task_id'] != ui['middle_rescan']
                    or stages[6]['inference'] != ui['middle_mapping']['runtime']):
                raise RuntimeError('City-only approval does not match the first rescan')
            stages = stages[:4] + stages[4 + len(middle):]
        if invalidated:
            rejected(*stages[4:], invalidated['step'], ui['rescan'], ui['expanded_image'])
        else:
            batch('expanded', stages[4], stages[5], stages[7], stages[8])
            if (stages[6]['task_id'] != ui['rescan'] or stages[6]['inference'] != ui['expanded_mapping']['runtime']
                    or stages[9]['already_matching_count'] != len(truth['retained'])
                    or stages[9]['entered_count'] != len(truth['second_edits_after_new_review'])):
                raise RuntimeError('Rescan is not tied to the recorded second batch')
    if set((folder / 'answers').iterdir()) != {folder / name for name in seen}:
        raise RuntimeError('Unexpected files in the saved answer history')


def verify_inspected_job(read, folder, attempt, events, ui, key):
    """Bind the saved job, pre-entry form, requested answers and completed edits to one review."""
    source = json.loads(read('original-job.json'))
    listing = read('original-job.txt')
    if (folder.name != ui['attempt'] or not re.fullmatch('[a-f0-9]{32}', attempt['attempt_id'])
            or not folder.name.endswith('-' + attempt['attempt_id'])
            or any(item['job_id'] != 'grouped-ui' for item in (source, attempt))
            or source['source_url'] != 'https://fixture.invalid/repeated-contacts.html'
            or attempt['job_url'] != source['source_url'] or listing != source['description'].encode()
            or hashlib.sha256(listing).hexdigest() != source['description_sha256']
            or not listing or ui['context_checked'] is not True or ui['rendered']['inspected'] != 1):
        raise RuntimeError('Inspection archive differs from the original job or session')
    if 'addition' in key:
        verify_rescan_archive(read, folder, events, ui, key['addition'])
        return
    if ui.get('listing_refused') or ui.get('career_refused'):
        allowed = {'page_capture_started', 'page_capture_segment', 'page_capture'}
        stages = [e for e in events if e['type'] not in allowed]
        expected = ['fields_inspected', 'page_inspected']
        if ui.get('during_generation'):
            expected.extend(['fields_inspected', 'page_inspected', 'navigation_mapping'])
        if ui.get('career_refused') and not ui.get('during_generation'):
            expected.append('form_invalidated')
        if [e['type'] for e in stages] != expected:
            raise RuntimeError('Unexpected activity after inspection')
        controls = {entry[0] for entry in key['applicant']}.union(key['untouched'])
        images = ['inspection_image']
        if ui.get('during_generation'):
            images.append('expanded_image')
            if (stages[-1]['task_id'] != ui['rescan']
                    or stages[-1]['inference'] != ui['expanded_mapping']['runtime']):
                raise RuntimeError('Missing new mapping receipt')
        files = set()
        for index, image in enumerate(images):
            fields, page = stages[2*index:2*index+2]
            files.add(folder / fields['answer_file'])
            observed = json.loads(read(fields['answer_file']))
            if (observed['type'] != 'fields_inspected' or len(observed['fields']) != len(controls)
                    or {f['selector'] for f in observed['fields']} != controls
                    or hashlib.sha256(base64.b64encode(read(page['screenshot']))).hexdigest() != ui[image]):
                raise RuntimeError('Inspection differs from the saved controls or image')
        if len(files) != len(images) or set((folder / 'answers').iterdir()) != files:
            raise RuntimeError('Expected separate inspection evidence without answer requests')
        return
    order = ['fields_inspected', 'page_inspected', 'fields_requested', 'fill_commands_verified', 'fields_filled']
    stages = [event for event in events if event['type'] in order]
    if ([e['type'] for e in stages] != order or not any(e['type'] == 'visual_capture' for e in events)
            or events.index(stages[-1]) >= next(i for i, e in enumerate(events) if e['type'] == 'visual_capture')):
        raise RuntimeError('Expected one inspection and one reviewed fill before capture')
    fields, page, request, verified, filled = stages
    picture = read(page['screenshot'])
    observed = json.loads(read(fields['answer_file']))['fields']
    requested = json.loads(read(request['answer_file']))
    answers = requested['answers']
    if 'sources' in key:
        links = {f['selector']: f['source_career_history'] for f in requested['fields']
                 if 'source_career_history' in f}
        if set(links) != set(key['sources']):
            raise RuntimeError('Missing or unexpected archived career source')
        for answer in ui['history_answers']:
            link = links[answer['selector']]
            if link['checked'] is not True or any(link[k] != v for k, v in answer['history_source'].items()):
                raise RuntimeError('Saved career provenance does not match the reviewed answer')
    result = json.loads(read(verified['outcome_file']))
    expected = {selector: (label, value) for selector, label, value in key['applicant']}
    controls = set(expected).union(key['untouched'])
    commands = result['completed_commands']
    if (not picture.startswith(b'\x89PNG\r\n\x1a\n')
            or hashlib.sha256(base64.b64encode(picture)).hexdigest() != ui['inspection_image']
            or len(observed) != len(controls) or {field['selector'] for field in observed} != controls
            or any(row['selector'] in expected and row['question'] != expected[row['selector']][0] for row in observed)
            or verified['answer_file'] != request['answer_file'] or result['answer_file'] != request['answer_file']
            or len(answers) != len(expected) or {row['field_selector']: row['value'] for row in answers}
            != {selector: {'text': value} for selector, (_, value) in expected.items()}
            or len(commands) != len(expected) or filled['entered_count'] != len(expected)
            or any(command['verified'] is not True for command in commands)
            or {row['selector']: row['label'] for row in commands}
            != {selector: label for selector, (label, _) in expected.items()}):
        raise RuntimeError('Saved form or answers do not match the reviewed selection')


def verify_workspace_archive(native, rows, swapped_viewport=None, *, inspection=None):
    """Reopen the fictional attempt after shutdown and bind each image to its saved readings."""
    root = native / 'workspace' / 'application-records'
    journals = list(root.glob('*/events.jsonl'))
    if len(journals) != 1 or [p for p in root.iterdir() if p.is_dir()] != [journals[0].parent]:
        raise RuntimeError('Expected exactly one reviewed attempt')
    folder = journals[0].parent

    def read(name):
        source = (folder / name).resolve(strict=True)
        if not source.is_relative_to(native.resolve()) or source.stat().st_size > 16 * 1024**2:
            raise RuntimeError('Unexpected archive file')
        return source.read_bytes()

    attempt = json.loads(read('attempt.json'))
    stale = inspection is not None and (inspection[0].get('listing_refused')
                                        or inspection[0].get('career_refused'))
    if (attempt['status'] != 'manual_review' or attempt['submitted'] is not None
            or attempt['submitted_by_waypoint'] is not False):
        raise RuntimeError('Unexpected delivery state in fictional archive')
    events = [json.loads(line) for line in read('events.jsonl').splitlines()]
    if inspection is not None:
        verify_inspected_job(read, folder, attempt, events, *inspection)
        if stale or inspection[0].get('stop_verified') or inspection[0].get('invalidated'):
            return
    stops = [e for e in events if e['type'] == 'visual_followup_stop_requested']
    task = inspection[0].get('stop_task') if inspection else None
    if [event['task_id'] for event in stops] != ([task] if task else []):
        raise RuntimeError('Missing, duplicate or unexpected stop in the saved attempt')
    if stops:
        trace = [e['type'] for e in events if e.get('task_id') == task]
        if (trace != ['visual_capture', 'visual_followup_stop_requested', 'visual_freshness_checked']
                or len([e for e in events if e['type'] == 'visual_focus_capture']) != 1):
            raise RuntimeError('Expected the stop during the first and only focused check')
    visual = [e for e in events if e['type'] in ('visual_capture', 'visual_freshness_checked')]
    seen = set()
    if inspection and inspection[0].get('worker_exit_verified'):
        capture, failure = visual.pop(), rows[-1]
        rows = rows[:-1]
        task = inspection[0]['admitted_detail']
        image = capture['screenshot']
        if (capture['type'] != 'visual_capture' or capture['task_id'] != task
                or not re.fullmatch(r'form-visual-review-b-[0-9a-f]{32}', task)
                or capture['result_file'] != f'visual-result-{task}.json'
                or not re.fullmatch(r'screenshots/[0-9]+[.]png', image)
                or capture['target_selector'] != failure['target_selector']
                or capture['presence_assisted'] is not True
                or len([e for e in events if e['type'] == 'visual_focus_capture']) != 1
                or hashlib.sha256(base64.b64encode(read(image))).hexdigest() != failure['screenshot_hash']):
            raise RuntimeError('Interrupted image does not match the saved attempt')
        saved = json.loads(read(capture['result_file']))
        if (saved['task_id'] != task or saved['status'] != 'failed' or 'visual_review' in saved
                or saved['error'] != failure['error']):
            raise RuntimeError('Missing or inconsistent archived worker failure')
        seen.update((task, image))
    if not rows or len(visual) != 2 * len(rows):
        raise RuntimeError('Incomplete archived review sequence')
    for row, capture, check in zip(rows, visual[::2], visual[1::2], strict=True):
        swapped = bool(swapped_viewport) and row is rows[-1]
        expected = 'changed' if swapped else 'same'
        task = capture['task_id']
        image = capture['screenshot']
        if (capture['type'] != 'visual_capture' or check['type'] != 'visual_freshness_checked'
                or not re.fullmatch(r'form-visual-review-b-[0-9a-f]{32}', task) or task in seen
                or not re.fullmatch(r'screenshots/[0-9]+[.]png', image) or image in seen
                or capture['result_file'] != f'visual-result-{task}.json'
                or check['task_id'] != task or check['status'] != expected
                or row['visual_freshness'] != expected or row['form_identity_status'] != expected
                or check['form_identity_status'] != expected
                or check['final_signature_status'] != 'same'
                or capture['target_selector'] != row['target_selector']
                or capture['page_signature'] != row['page_signature']):
            raise RuntimeError('Stale or misbound archived capture')
        seen.update((task, image))
        if swapped:
            final = check['screenshot']
            if (not re.fullmatch(r'screenshots/[0-9]+[.]png', final) or final in seen
                    or check['live_values_verified'] != 0
                    or check['live_values_unconfirmed'] != len(check['comparisons'])
                    or check['viewport_fallback'] != bool(row['target_selector'])
                    or hashlib.sha256(base64.b64encode(read(final))).hexdigest() != swapped_viewport):
                raise RuntimeError('Missing independent image or stale matches retained after form change')
        saved = json.loads(read(capture['result_file']))
        # The image receipt hashes its base64 transport. DOM comparisons are
        # added only after the immutable transcription has been recorded.
        if (hashlib.sha256(base64.b64encode(read(image))).hexdigest() != row['screenshot_hash']
                or saved['task_id'] != task or saved['status'] != 'complete'
                or saved['visual_review']['comparisons'] != [
                    {k: v for k, v in comparison.items() if k != 'dom_status'}
                    for comparison in check['comparisons']]
                or dict(saved['visual_review'], comparisons=check['comparisons']) != row['visual_review']):
            raise RuntimeError('Archived pixels or readings differ from the workspace')


def verify_progressive(profile, native, result):
    """Check all approvals and native commands against the independent address fixture."""
    fixture = REPO / 'apps/web_app/tests/fictional-form-vision/progressive-address-truth.json'
    key = json.loads(fixture.read_bytes())
    mapping = result['mapping']
    visual = mapping['visual']
    for name, remaining in [('remount', 1), ('drop', 0)]:
        before = (native / f'{name}-before.png').read_bytes()
        if (mapping['hidden_changes'][name] != {'rejected': True, 'remaining': remaining}
                or not before.startswith(b'\x89PNG\r\n\x1a\n') or len(before) <= 8
                or before != (native / f'{name}-after.png').read_bytes()):
            raise RuntimeError('Missing identical-pixel hidden input refusal')
    if (len({stage['inspection'] for stage in mapping['stages']}) != len(key['reviews'])
            or mapping['negative']['comparisons'][0]['status'] != 'differs_from_transcription'):
        raise RuntimeError('Missing fresh inspections or wrong postal code accepted')
    for stage, batch, expected in zip(mapping['stages'], mapping['archive'], key['reviews'], strict=True):
        verify_visual_chain(profile, stage['runtime'], [visual['visual_review']])
        last = not expected['hidden_required']
        selectors = (expected['retain'] if last else []) + expected['enter']
        if (batch['type'] != ('fill_commands_verified' if last else 'fill_incomplete')
                or [r['field_selector'] for r in batch['requested']] != selectors
                or [r['selector'] for r in batch['completed']] != selectors):
            raise RuntimeError('Incorrect address approval or command sequence')
        for action, request in zip(batch['completed'], batch['requested'], strict=True):
            selector = action['selector']
            if (action['verified'] is not True or selector in key['never_enter']
                    or action.get('already_matching', False) != (selector in expected['retain'])
                    or request['value'] != {'text': key['profile'][key['profile_keys'][selector]]}):
                raise RuntimeError('Unexpected saved value or repeated address entry')
    verify_workspace_archive(native, [visual])


def rendered_job_limits(available, reserve):
    """Return worker and outer Job caps. A hot shared model is outside both."""
    return WORKER_GIB, qualification_budget(available, reserve, client_gib=4) // 1024**3


def verify_heading_probe(result, native, scenario, scale=1):
    """Grade the two fictional sections independently of the DOM and value checks."""
    truth = REPO / 'apps/web_app/tests/fictional-form-vision/contact-truth.json'
    expected = json.loads(truth.read_bytes())[scenario]['heading_checks']
    mapping = result['mapping']
    rows = mapping['headings']
    if type(mapping.get('heading_scale')) is not int or mapping['heading_scale'] != scale:
        raise RuntimeError('Unexpected heading image scale')
    prefix = 'waypoint-captured:' + mapping['child_scope']['id'] + ':'
    frames = result['runtime']['frames']
    if (not rows or len(rows) != len(expected) or len(frames) <= len(rows)
            or {row['selector'] for row in rows} != {prefix + selector for selector in expected}):
        raise RuntimeError('Missing or duplicated section evidence')
    matched = 0
    for i, (row, frame) in enumerate(zip(rows, frames[-len(rows):], strict=True)):
        source = (native / 'vision-fixtures' / f'heading-source-{i}.png').read_bytes()
        if not source or row.get('source_sha256') != hashlib.sha256(base64.b64encode(source)).hexdigest():
            raise RuntimeError('Heading source capture changed')
        image = (native / 'vision-fixtures' / f'heading-{i}.png').read_bytes()
        encoded = hashlib.sha256(base64.b64encode(image)).hexdigest()
        label = expected[row['selector'][len(prefix):]]
        correct = row['observed'] == label
        if (row['expected'] != label or row['index'] != 0 or row['matched'] is not correct
                or row['image_base64_sha256'] != encoded or frame['image_base64_sha256'] != encoded
                or frame['png_sha256'] != hashlib.sha256(image).hexdigest()):
            raise RuntimeError('Heading result disagrees with the fixture or model input')
        matched += int(correct)
    return {'matched': matched, 'total': len(rows)}


def verify_cross_site_decoding(result, seed):
    """Check that the experiment changed only vision sampling and recorded token use."""
    runtime = result['runtime']
    expected = ({'temperature': 0} if seed is None else
                {'temperature': 1, 'top_k': 20, 'top_p': 0.95, 'min_p': 0,
                 'penalty_repeat': 1, 'penalty_present': 0, 'seed': seed})
    if (runtime.get('sampling') != expected
            or result['mapping']['runtime'].get('sampling') != {'temperature': 0}):
        raise RuntimeError('Unexpected Strata decoding profile')
    frames = runtime['frames']
    if (not frames or len(frames) != runtime['verified_completions']
            or any(type(f.get('reasoning_tokens')) is not int
                   or not 0 < f['reasoning_tokens'] <= f['usage']['completion_tokens'] - 3 for f in frames)
            or sum(f['reasoning_tokens'] for f in frames) != runtime['decode_timing']['reasoning_tokens']):
        raise RuntimeError('Incomplete visual reasoning token evidence')


def verify_dense_capture(result, native, scenario):
    """Prove the frozen 900 by 620 CSS viewport was captured at 125 percent."""
    image = (native / 'vision-fixtures' / f'{scenario}.png').read_bytes()
    if (image[:16] != b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR'
            or int.from_bytes(image[16:20], 'big') != 1125
            or int.from_bytes(image[20:24], 'big') != 775
            or result['runtime']['frames'][0]['png_sha256'] != hashlib.sha256(image).hexdigest()):
        raise RuntimeError('Unexpected full-frame dimensions or model input')


def grade_structured_overview(result, scenario):
    """Check each repeated control and both blank values without joining headings to labels."""
    truth = REPO / 'apps/web_app/tests/fictional-form-vision/contact-truth.json'
    key = json.loads(truth.read_bytes())[scenario]
    headings = key['heading_checks']
    empty_group = headings[key['untouched'][0]]
    expected = []
    for _, scoped, value in key['applicant']:
        group, label = scoped.split(' — ')
        expected.extend([{'sections': [group], 'label': label, 'visible_value': value},
                         {'sections': [empty_group], 'label': label, 'visible_value': ''}])
    rows = result['cases'][0]['raw']['Ok']['structured_observations']
    if not isinstance(rows, list):
        raise RuntimeError('Missing structured visual observations')
    return {'matched': sum(rows.count(row) == 1 for row in expected),
            'total': len(expected), 'observed': len(rows)}


def verify_overview_only(result, scenario):
    """Bind the sole visual input to the selected unchanged child form, even on a failed grade."""
    frames = result['runtime']['frames']
    cases = result['cases']
    if (len(frames) != 1 or len(cases) != 2 or cases[0]['id'] != scenario
            or cases[1]['id'] != 'counterfactual_reviewed_answer'
            or cases[1]['reuses_image_and_transcription'] != scenario
            or cases[0]['focused'] != [] or 'headings' in result['mapping']
            or cases[0]['frame_unchanged'] is not True
            or not frames[0]['image_base64_sha256']
            or frames[0]['image_base64_sha256'] != cases[0]['image_base64_sha256']):
        raise RuntimeError('Missing or inconsistent overview-only evidence')
    return frames[0]['image_base64_sha256']


def main():
    """Run the selected fictional saved-history drafting qualification.

    Returns:
        None; retains scoped qualification evidence.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--strata', action='store_true', help='Use the configured Strata profile')
    overview = parser.add_mutually_exclusive_group()
    overview.add_argument('--overview-only', action='store_true', help='Grade just the complete application frame without focused recovery')
    overview.add_argument('--structured-overview', action='store_true',
                          help='Grade the whole child form with separate heading, label and value outputs')
    overview.add_argument('--dense-overview', action='store_true',
                          help='Grade the same whole child form rasterized at 125 percent by Chromium')
    overview.add_argument('--heading-probe', action='store_true', help='Read isolated cross-site section headings without expected answers')
    parser.add_argument('--double-headings', action='store_true', help='Duplicate every heading pixel in both dimensions for a matched comparison')
    parser.add_argument('--vision-seed', type=int,
                        help='Compare Qwen thinking sampling against greedy cross-site vision with a fixed seed')
    entry = parser.add_mutually_exclusive_group()
    entry.add_argument('--map-contacts', action='store_true',
                       help='Exercise Strata contact planning, entry and live verification on a separate page')
    entry.add_argument('--grouped-contacts', choices=(*CROSS_SITE_CONTACTS,
                                                    'conditional-contact', 'progressive-address',
                                                    'residence-fr', 'residence-es', 'residence-nl', 'career-order', 'career-return'),
                       help='Map identical labels across separately named people and verify untouched fields')
    workspace = parser.add_mutually_exclusive_group()
    workspace.add_argument('--cross-site', action='store_true',
                           help='Plan and verify contacts in a sealed separate-site child document')
    workspace.add_argument('--workspace-ui', action='store_true',
                           help='Drive one isolated reviewed fill from the rendered workspace')
    workspace.add_argument('--workspace-closeups', action='store_true',
                        help='Exercise focused workspace review on both grouped applicant fields')
    entry.add_argument('--progressive-address', action='store_true',
                       help='Review three successive address fields and verify the saved responses')
    entry.add_argument('--conditional-entry', action='store_true',
                       help='Verify that a revealed field interrupts the batch and requires a fresh plan')
    entry.add_argument('--cancel-rescan', action='store_true',
                       help='Stop a conditional rescan during real generation and reopen its partial record')
    parser.add_argument('--native-appdata', type=Path,
                        help='Private APPDATA under target with the installed native runtime and managed GGUF')
    parser.add_argument('--suite', choices=SUITES, default='history-drafts')
    add_profile_arguments(parser)
    parser.add_argument('--frame-replay', type=Path, help='Original fictional frame replay result')
    parser.add_argument('--frame-focus', choices=('none', 'plain', 'verified'),
                        help='Also verify every independently bound control crop by default')
    parser.add_argument('--browser-bundle', type=Path,
                        help='Verified private Chromium engine directory for the isolated browser suites')
    parser.add_argument('--literal-fixture', type=Path,
                        help='Frozen fictional image fixture for literal-vision')
    parser.add_argument('--literal-only', action='store_true',
                        help='Use the two literal reads from the retained comparison')
    parser.add_argument('--paired-fixture', type=Path,
                        help='Frozen capture pair and read mode for paired-image-vision')
    parser.add_argument('--career-date-change', action='store_true',
                        help='Change one start date and verify the prior year is rejected at narrow width')
    parser.add_argument('--recover-rescan', action='store_true',
                        help='Reinspect the replacement, select only the new field and finish the progressive review')
    mutation = parser.add_mutually_exclusive_group()
    parser.add_argument('--during-history', action='store_true',
                        help='Replace the employment row while Strata is generating history advice')
    mutation.add_argument('--replace-career-row', action='store_true',
                          help='Replace the selected employment row before the fill handler runs')
    mutation.add_argument('--pending-change', choices=('replace', 'remove', 'earlier'),
                          help='Change the progressive replay between evidence capture and publication')
    mutation.add_argument('--stop-rescan', action='store_true',
                          help='Click Stop page review during a live conditional workspace rescan')
    mutation.add_argument('--exit-closeup', action='store_true',
                          help='Interrupt the first focused visual worker after one native token and reopen')
    mutation.add_argument('--stop-closeups', action='store_true',
                          help='Stop further automatic close-ups during a running field check and reopen')
    mutation.add_argument('--stale-listing', action='store_true',
                          help='Change the saved description after inspection and require refusal before entry')
    mutation.add_argument('--swap-sections', action='store_true',
                        help='Reassign the fictional captions after capture and require a manual stop')
    mutation.add_argument('--check-reload', action='store_true',
                          help='Check a same-URL document replacement before conditional entry')
    mutation.add_argument('--replace-control', action='store_true',
                          help='Replace one input without changing its schema or pixels during full-page review')
    args = parser.parse_args()
    if args.structured_overview or args.dense_overview:
        args.overview_only = True
    if args.overview_only and (not args.strata or not args.cross_site):
        parser.error('--overview-only requires --strata --cross-site')
    if args.double_headings and not args.heading_probe:
        parser.error('--double-headings requires --heading-probe')
    if args.heading_probe and (not args.strata or not args.cross_site):
        parser.error('--heading-probe requires --strata --cross-site')
    if args.vision_seed is not None and (not args.strata or not args.cross_site
                                         or not 1 <= args.vision_seed <= 2**32 - 1):
        parser.error('--vision-seed requires --strata --cross-site and a positive 32-bit seed')
    if args.cross_site and args.grouped_contacts not in CROSS_SITE_CONTACTS:
        parser.error('--cross-site requires --grouped-contacts from ' + ', '.join(CROSS_SITE_CONTACTS))
    career = args.grouped_contacts in ('career-order', 'career-return')
    if args.during_history and not args.replace_career_row:
        parser.error('--during-history requires --replace-career-row')
    if args.replace_career_row and args.grouped_contacts != 'career-order':
        parser.error('--replace-career-row requires --grouped-contacts career-order')
    if args.career_date_change and args.grouped_contacts != 'career-order':
        parser.error('--career-date-change requires --grouped-contacts career-order')
    if career and (not args.workspace_ui or args.stale_listing or args.swap_sections):
        parser.error('Career order requires --workspace-ui without listing or heading changes')
    translated = args.grouped_contacts in ('residence-fr', 'residence-es', 'residence-nl')
    if translated and (not args.workspace_ui or args.stale_listing or args.swap_sections):
        parser.error('Translated residence forms require --workspace-ui without mutations')
    progressive = args.grouped_contacts == 'progressive-address'
    addition = progressive or args.grouped_contacts == 'conditional-contact'
    if args.recover_rescan and args.pending_change != 'replace':
        parser.error('--recover-rescan requires --pending-change replace')
    if args.pending_change and not (progressive and args.workspace_ui):
        parser.error('--pending-change requires --grouped-contacts progressive-address --workspace-ui')
    if args.stop_rescan and not addition:
        parser.error('--stop-rescan requires --grouped-contacts conditional-contact')
    if addition and (not args.workspace_ui or args.stale_listing or args.swap_sections):
        parser.error(f'{args.grouped_contacts} requires --workspace-ui without stale listing or swapped sections')
    if args.exit_closeup and (not args.workspace_ui or args.grouped_contacts != 'contact-regions'):
        parser.error('--exit-closeup requires --workspace-ui --grouped-contacts contact-regions')
    if args.stop_closeups and (not args.workspace_ui or args.grouped_contacts != 'contact-regions'):
        parser.error('--stop-closeups requires --workspace-ui --grouped-contacts contact-regions')
    if args.stale_listing and not args.workspace_ui:
        parser.error('--stale-listing requires --workspace-ui')
    if args.check_reload and not args.conditional_entry:
        parser.error('--check-reload requires --conditional-entry')
    if args.replace_control and (not args.workspace_ui or args.grouped_contacts != 'contact-sections'):
        parser.error('--replace-control requires --workspace-ui --grouped-contacts contact-sections')
    if args.swap_sections and not args.workspace_ui:
        parser.error('--swap-sections requires --workspace-ui')
    if args.workspace_ui and not args.grouped_contacts:
        parser.error('--workspace-ui requires --grouped-contacts')
    if args.workspace_closeups and not args.grouped_contacts:
        parser.error('--workspace-closeups requires --grouped-contacts')
    conditional = args.conditional_entry or args.cancel_rescan or args.progressive_address
    mapping = args.map_contacts or conditional or args.grouped_contacts is not None
    if mapping and not args.strata:
        parser.error('Contact entry suites require --strata')
    if mapping and args.suite != 'rendered-form-vision':
        parser.error('Contact entry suites require --suite rendered-form-vision')
    shell = shutil.which('pwsh') or shutil.which('powershell')
    if os.name != 'nt' or not shell:
        parser.error('Windows and PowerShell are required')
    preparation = args.suite == 'preparation'
    if preparation and not args.strata:
        parser.error('preparation requires --strata and a running shared Muse instance')
    if args.strata:
        if args.native_appdata:
            parser.error('Strata uses a fresh private APPDATA directory')
        profile = strata_profile(args, parser)
    else:
        if not args.native_appdata:
            parser.error('--native-appdata is required for the selected runtime')
        appdata = args.native_appdata.resolve(strict=True)
        if (not appdata.is_relative_to(REPO / 'target') or not appdata.is_dir()
                or args.native_appdata.is_symlink() or args.native_appdata.is_junction()):
            parser.error('Select an ordinary private APPDATA directory under target')
        profile = select_profile(args, parser, REPO / 'target')
    device_only = args.suite == 'rocm-device'
    if device_only and not args.rocm_candidate:
        parser.error('The ROCm device check requires --rocm-candidate')
    if device_only and args.embedded_mtp:
        parser.error('The ROCm device check does not generate draft tokens')
    frame_mode = args.suite == 'recorded-frame-vision'
    if frame_mode != bool(args.frame_replay) or (args.frame_focus and not frame_mode):
        parser.error('--frame-replay and --frame-focus are options for the recorded-frame-vision suite')
    history_mode = args.suite == 'history-advice'
    if history_mode and not args.strata:
        parser.error('history-advice requires --strata')
    rendered_mode = args.suite in ('rendered-form-vision', 'history-advice')
    if rendered_mode != bool(args.browser_bundle):
        parser.error('Select --browser-bundle for rendered-form-vision or history-advice only')
    if rendered_mode:
        engine = args.browser_bundle.resolve(strict=True)
        binary = engine / 'chrome-headless-shell.exe'
        if (not engine.is_relative_to(REPO / 'target') or not engine.is_dir()
                or args.browser_bundle.is_symlink() or args.browser_bundle.is_junction()
                or binary.is_symlink() or not binary.is_file()):
            parser.error('Select an ordinary packaged headless engine directory under target')
    frame_focus = args.frame_focus or 'verified'
    if frame_mode:
        frame_parser = REPO / 'tools/recorded_frame_vision.py'
        parser_sha = digest(frame_parser)
        frame_input = recorded_frame_vision(args.frame_replay, frame_focus != 'none', frame_focus == 'verified')
    literal_mode = args.suite == 'literal-vision'
    if literal_mode != bool(args.literal_fixture) or (args.literal_only and not literal_mode):
        parser.error('--literal-fixture and --literal-only apply to literal-vision')
    if literal_mode:
        original_literal = args.literal_fixture.resolve(strict=True)
        if (not original_literal.is_relative_to(REPO / 'target') or not original_literal.is_file()
                or args.literal_fixture.is_symlink() or original_literal.stat().st_size > 128 * 1024):
            parser.error('Select a bounded fictional image fixture under target')
        literal_bytes = original_literal.read_bytes()
        literal_input = json.loads(literal_bytes)
        if (not isinstance(literal_input, dict) or 'cases' not in literal_input
                or set(literal_input) - {'cases', 'python', 'selection', 'literal_only'}):
            parser.error('Unexpected literal image fixture schema')
    paired_mode = args.suite == 'paired-image-vision'
    if paired_mode != bool(args.paired_fixture):
        parser.error('Select --paired-fixture only for paired-image-vision')
    if paired_mode:
        original_pair = args.paired_fixture.resolve(strict=True)
        if (not original_pair.is_relative_to(REPO / 'target') or not original_pair.is_file()
                or args.paired_fixture.is_symlink() or args.paired_fixture.is_junction()
                or original_pair.stat().st_size > 128 * 1024):
            parser.error('Select a bounded paired image fixture under target')
        pair_bytes = original_pair.read_bytes()
    gib = 1024**3
    reserve = physical_reserve_bytes()
    available = available_physical_bytes()
    if device_only:
        budget = 6 * gib
    elif rendered_mode and args.strata:
        form_budget, job_budget = rendered_job_limits(available, reserve)
        budget = job_budget * gib
    elif args.strata:
        budget = qualification_budget(available, reserve, client_gib=2)
    elif args.suite == 'grounded-answers':
        # Prior compiled answer runs peaked below 17 GiB. The measured
        # device-local replay peaked at 17.40 GiB of native Job commit.
        budget = 19 * gib
    else:
        budget = min(22, (available - reserve) // gib) * gib
        if budget < 20 * gib:
            parser.error('The model qualification needs a 20 GiB job and 10% host reserve')
    if available < budget + reserve:
        parser.error(f'This qualification needs a {budget // gib} GiB job and '
                     f'{reserve // gib} GiB host reserve ({available / gib:.2f} GiB available)')
    test, evidence, scope = SUITES[args.suite]
    folder = Path(tempfile.mkdtemp(prefix=f'{args.suite}-run-', dir=REPO / 'target'))
    if args.strata:
        appdata = folder / 'appdata'
        appdata.mkdir()
    print('Draft qualification:', folder, flush=True)
    # Keep the controlled app environment and record the same build scope as rehearsal.
    receipt = {'complete': False, 'scope': scope, 'suite': args.suite,
               'engine': 'Strata' if args.strata else 'llama.cpp',
               'sources': source_snapshot(REPO), 'launcher_sha256': digest(Path(__file__))}
    receipt['runtime_profile'] = profile.expected
    if args.cancel_rescan:
        receipt['scope'] = 'Strata mapping cancellation and partial evidence recovery without a visual grade'
    elif args.progressive_address:
        receipt['scope'] = 'Strata consecutive required address reveals and retained native values'
    elif args.conditional_entry:
        receipt['scope'] = 'Strata conditional select, stale plan refusal and separately reviewed entry'
    elif args.grouped_contacts:
        receipt['scope'] = 'Strata repeated contact labels and independent selector checks'
        receipt['fixture'] = args.grouped_contacts
    elif args.map_contacts:
        receipt['scope'] = 'Strata contact mapping, typed entry and independent visual and native review'
    if profile.recipe_sha256 is not None:
        receipt['rocm_recipe_sha256'] = profile.recipe_sha256
    memory = RamSamples()
    memory.thread.start()
    try:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(('WAYPOINT_', 'LLAMA_ARG_', 'GGML_', 'SJS_STRATA_'))}
        env.update(APPDATA=str(appdata), WAYPOINT_HISTORY_DRAFT_CONTAINED='1',
                   CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1',
                   CARGO_TERM_COLOR='never', PYTHONUTF8='1')
        env.update(profile.environment)
        if rendered_mode and args.strata:
            receipt['form_worker_budget_gib'] = form_budget
            receipt['form_job_budget_gib'] = job_budget
            receipt['admission_available_bytes'] = available
        if mapping:
            env['SJS_STRATA_MAPPING'] = '1'
        if args.cross_site:
            env['WAYPOINT_CROSS_SITE_CONTACTS'] = '1'
            if args.overview_only:
                env['WAYPOINT_OVERVIEW_ONLY'] = '1'
                receipt['overview_only'] = True
                if args.dense_overview:
                    env['WAYPOINT_DENSE_OVERVIEW'] = '1'
                    receipt['dense_overview'] = True
                if args.structured_overview:
                    env['WAYPOINT_STRUCTURED_OVERVIEW'] = '1'
                    receipt['structured_overview'] = True
            if args.heading_probe:
                env['WAYPOINT_HEADING_PROBE'] = '1'
                env['WAYPOINT_HEADING_DOUBLE'] = '1' if args.double_headings else '0'
                receipt['heading_scale'] = 2 if args.double_headings else 1
                receipt['heading_probe'] = True
            if args.vision_seed is not None:
                env['WAYPOINT_STRATA_VISION_SEED'] = str(args.vision_seed)
                receipt['vision_seed'] = args.vision_seed
            receipt['scope'] = 'Strata planning, recorded child entry, blind visual and parent readback'
        if args.grouped_contacts:
            env['WAYPOINT_GROUPED_CONTACTS'] = args.grouped_contacts
            if career:
                env['SJS_STRATA_HISTORY'] = '1'
                if args.career_date_change:
                    env['WAYPOINT_CAREER_DATE_CHANGE'] = '1'
                receipt['scope'] = 'Reviewed mixed career rows and source links through entry and visual review'
            if args.workspace_ui:
                playwright = (REPO / 'target/layout-qa/node_modules/playwright-core').resolve(strict=True)
                node = shutil.which('node')
                if not node:
                    parser.error('Node.js is required for --workspace-ui')
                scripts = REPO / 'apps/web_app/scripts'
                ui_inputs = [REPO / 'tools/qualify_ui_pair.py', playwright / 'package.json', scripts / 'qualify-review.cjs',
                             scripts / 'isolated-playwright.cjs', scripts / 'qualify-live-contacts.cjs',
                             REPO / 'crates/waypoint_browser/src/rehearsal_worker.py',
                             REPO / 'crates/waypoint_browser/src/rehearsal_replay.py']
                receipt['ui_inputs'] = [digest(file) for file in ui_inputs]
                receipt['scope'] = 'One HTTP workspace, saved job, isolated inspection, reviewed entry and automatic visual review'
                if translated:
                    receipt['scope'] = 'Rendered residence sections, profile isolation, visual comparisons and archive recovery'
                if addition:
                    receipt['scope'] = 'Rendered approved entry, automatic conditional rescan and independent second review'
                if progressive:
                    receipt['scope'] = 'Three rendered reviews with two successive reveals at 390 by 844'
                if args.pending_change:
                    env['WAYPOINT_PENDING_CHANGE'] = args.pending_change
                    receipt['scope'] = 'Invalidate a pending rescan after capture and before publication'
                if args.recover_rescan:
                    env['WAYPOINT_RECOVER_RESCAN'] = '1'
                    receipt['scope'] = 'Retire a stale proposal, reinspect and explicitly review a new answer'
                if args.stop_rescan:
                    env['WAYPOINT_CANCEL_RESCAN'] = '1'
                    receipt['scope'] = 'Interrupt the rendered automatic rescan during generation and reload'
                if args.exit_closeup:
                    env['WAYPOINT_EXIT_CLOSEUP'] = '1'
                    receipt['scope'] = 'Abrupt worker exit after one focused token and recovery across reopen'
                if args.stop_closeups:
                    env['WAYPOINT_STOP_CLOSEUPS'] = '1'
                    receipt['scope'] = 'Stop a running close-up sequence after one field and verify the partial record'
                if args.replace_career_row:
                    env['WAYPOINT_REPLACE_CAREER_ROW'] = '1'
                    receipt['scope'] = 'Replace an employment row between reviewed selection and native entry'
                if args.stale_listing:
                    env['WAYPOINT_STALE_LISTING'] = '1'
                    receipt['scope'] = 'Two saved jobs, changed description and refused entry with inspection-only evidence'
                if args.during_history:
                    env['WAYPOINT_DURING_HISTORY'] = '1'
                    receipt['scope'] = 'Replace an employment row during generation and retain unrelated edits'
                if args.replace_control:
                    env['WAYPOINT_REPLACE_CONTROL'] = '1'
                    receipt['scope'] = 'Rendered workspace, replaced input with unchanged schema, values and pixels'
                if args.swap_sections:
                    env['WAYPOINT_SWAP_SECTIONS'] = '1'
                    receipt['scope'] = 'Rendered workspace, unchanged pixels and reassigned section labels'
                env.update(WAYPOINT_LIVE_REVIEW_UI='1', WAYPOINT_UI_HANDOFF=str(folder / 'ui-pair.private'),
                           WAYPOINT_UI_NODE=node,
                           WAYPOINT_UI_PLAYWRIGHT=str(playwright))
            if args.workspace_closeups:
                env['WAYPOINT_WORKSPACE_CLOSEUPS'] = '1'
                receipt['scope'] = 'Strata workspace close-ups, retained evidence and stale value refusal'
        if args.check_reload:
            env['WAYPOINT_CHECK_RELOAD'] = '1'
        if conditional:
            env['WAYPOINT_CONDITIONAL_ENTRY'] = '1'
        if args.progressive_address:
            env['WAYPOINT_PROGRESSIVE_ADDRESS'] = '1'
        if args.cancel_rescan:
            env['WAYPOINT_CANCEL_RESCAN'] = '1'
        if preparation:
            local = folder / 'local'
            local.mkdir()
            env.update(LOCALAPPDATA=str(local), CARGO_INCREMENTAL='0')
        if device_only or preparation:
            env['CARGO_BUILD_JOBS'] = '1'
        if frame_mode:
            frames = folder / 'frame-vision-input.private.json'
            frames.write_text(json.dumps(frame_input, separators=(',', ':')), encoding='utf-8')
            receipt['frame_focus'] = frame_focus
            receipt['frame_input_sha256'] = digest(frames)
            receipt['frame_parser_sha256'] = parser_sha
            env.update(WAYPOINT_NATIVE_FRAME_VISION_INPUT=str(frames),
                       WAYPOINT_NATIVE_FRAME_VISION_SHA256=receipt['frame_input_sha256'],
                       WAYPOINT_NATIVE_FRAME_VISION_FOCUS=frame_focus)
        if rendered_mode:
            receipt['browser_sha256'] = digest(binary)
            if history_mode:
                fixture = REPO / 'apps/web_app/tests/form-career-repeated.html'
                content = folder / 'content'
                content.mkdir()
                entry = content / fixture.name
                entry.write_bytes(fixture.read_bytes())
                receipt['fixture_sha256'] = digest(entry)
                config = dict(schema=1, engine_root=str(engine), engine_files=inventory(engine),
                              content_root=str(content), content_files={entry.name: receipt['fixture_sha256']},
                              entry=entry.name, seconds=1950)
                manifest = folder / 'browser.private.json'
                manifest.write_text(json.dumps(config), encoding='utf-8')
                receipt['manifest_sha256'] = digest(manifest)
                env.update(WAYPOINT_NATIVE_HISTORY_FIXTURE=str(manifest),
                           WAYPOINT_NATIVE_HISTORY_FIXTURE_SHA256=receipt['manifest_sha256'])
            else:
                env.update(WAYPOINT_NATIVE_VISION_BROWSER=str(engine))
        if literal_mode:
            literal = folder / 'literal-vision-input.private.json'
            literal.write_text(json.dumps({
                'cases': literal_input['cases'],
                'literal_only': args.literal_only or literal_input.get('literal_only', False),
            }, separators=(',', ':')), encoding='utf-8')
            receipt['literal_original_sha256'] = digest(original_literal)
            receipt['literal_input_sha256'] = digest(literal)
            env.update(WAYPOINT_LITERAL_VISION_FIXTURE=str(literal),
                       WAYPOINT_LITERAL_VISION_FIXTURE_SHA256=receipt['literal_input_sha256'])
        if paired_mode:
            pair = folder / 'paired-vision-input.private.json'
            pair.write_bytes(pair_bytes)
            receipt['paired_fixture_sha256'] = digest(pair)
            env.update(WAYPOINT_PAIRED_VISION_FIXTURE=str(pair),
                       WAYPOINT_PAIRED_VISION_FIXTURE_SHA256=receipt['paired_fixture_sha256'])
        log = folder / 'native.private.log'
        command = [shell, '-NoProfile', '-NonInteractive', '-File',
                   str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
                   test, '-Ignored', '-NoCapture']
        # The template planner shares the document workflow's one-hour deadline.
        seconds = 3930 if args.suite == 'template-planning' else 2100
        # Reopening checks storage only. Keep the unwrapped test command for it.
        launch = command
        if args.workspace_ui:
            launch = [sys.executable, '-I', '-B', str(REPO / 'tools/qualify_ui_pair.py'), '--own', *command]
        run_with_private_scratch(launch, env, log, receipt, seconds, budget, reserve)
        text = log.read_text(encoding='utf-8')
        matches = re.findall(rf'{re.escape(evidence)}: (.+)', text)
        if len(matches) != (2 if preparation else 1):
            raise RuntimeError('Missing or ambiguous native evidence. Inspect ' + str(log))
        if not device_only and not preparation:
            native = Path(matches[0].strip()).resolve(strict=True)
            if history_mode:
                # Rust canonicalizes Windows paths to the extended form.
                # Require the exact directory the launcher created.
                if not native.samefile(folder):
                    raise RuntimeError('History evidence belongs to a different run')
                native = folder
            if not native.is_relative_to((REPO / 'target').resolve(strict=True)):
                raise RuntimeError('Evidence escaped its private directory')
            result = native / 'results.private.json'
            receipt['native'] = str(native)
            if result.is_file():
                if args.cross_site:
                    payload = result.read_bytes()
                    receipt['result_sha256'] = hashlib.sha256(payload).hexdigest()
                    data = json.loads(payload)
                    if data.get('runtime') and data['runtime'].get('frames'):
                        verify_cross_site_decoding(data, args.vision_seed)
                        if args.overview_only:
                            receipt['overview_base64_sha256'] = verify_overview_only(data, args.grouped_contacts)
                            if args.dense_overview:
                                verify_dense_capture(data, native, args.grouped_contacts)
                            if args.structured_overview:
                                score = grade_structured_overview(data, args.grouped_contacts)
                                receipt['structured_fields'] = score
                                if not score['matched'] == score['total'] == score['observed']:
                                    raise RuntimeError('Whole-form section, label or value mismatch')
                    elif not receipt['run']['exit_code']:
                        raise RuntimeError('Missing visual decoding evidence')
                else:
                    receipt['result_sha256'] = digest(result)
                if args.heading_probe:
                    if data.get('runtime') and (data.get('mapping') or {}).get('headings'):
                        receipt['headings'] = verify_heading_probe(
                            data, native, args.grouped_contacts, receipt['heading_scale'])
                    score = receipt.get('headings')
                    if not receipt['run']['exit_code'] and (not score or score['matched'] != score['total']):
                        raise RuntimeError('Incomplete heading comparison')
        if receipt['run']['exit_code']:
            raise RuntimeError('Local-model qualification failed; inspect ' + str(log))
        receipt['tests'] = test_denominator(text, 'rust', 1)
        if preparation:
            documents = [json.loads(line) for line in matches]
            if len({(row['version'], row['control_version'], row['engine_sha256'])
                    for row in documents}) != 1:
                raise RuntimeError('The engine changed between documents')
            if ([row['kind'] for row in documents] != ['cv', 'cover_letter']
                    or any(row['model'] != MODEL or row['completions'] < 1 or row['paragraphs'] < 1
                           or row['minimum_free_ram'] < reserve for row in documents)):
                raise RuntimeError('Incomplete shared document evidence')
            receipt['documents'] = documents
        elif device_only:
            device = json.loads(matches[0])
            receipt['device_probe'] = device
            expected = profile.expected
            if (device['build'] != expected['version'] or device['commit'] != expected['commit']
                    or device['target'] != expected['device_target'] or device['backend'] != expected['backend']
                    or device['runtime_inventory_sha256'] != expected['runtime_inventory_sha256']
                    or device['probe_tree_drained'] is not True):
                raise RuntimeError('The owned device probe did not verify the selected ROCm bundle')
        else:
            if 'result_sha256' not in receipt:
                raise RuntimeError('Missing native result')
            result_data = data if args.cross_site else json.loads(result.read_bytes())
            if args.suite != 'history-drafts' and result_data['complete'] is not True:
                raise RuntimeError('Model criteria or runtime teardown were not verified')
            if args.cross_site and digest(result) != receipt['result_sha256']:
                raise RuntimeError('Cross-site evidence changed during verification')
            if args.stale_listing or args.replace_career_row or args.stop_rescan or (args.pending_change and not args.recover_rescan):
                if result_data['runtime'] != result_data['mapping']['runtime']:
                    raise RuntimeError('Unexpected additional model activity')
                verify_planner(profile, result_data['runtime'])
            elif history_mode:
                receipt['reload_image_sha256'] = digest(native / 'before-reload.png')
                if receipt['reload_image_sha256'] != digest(native / 'after-reload.png'):
                    raise RuntimeError('The career form changed appearance across reload')
                runtimes = result_data['runtimes']
                if (set(runtimes) != {'selected', 'automatic', 'whole'}
                        or len({runtime['profile_sha256'] for runtime in runtimes.values()}) != 1
                        or result_data['cancelled']['status'] != 'failed'
                        or result_data['browser_closed'] is not True
                        or result_data['reload_refused'] is not True
                        or digest(fixture) != receipt['fixture_sha256'] or digest(entry) != digest(fixture)
                        or digest(manifest) != receipt['manifest_sha256']):
                    raise RuntimeError('Incomplete history advice qualification')
                for runtime in runtimes.values():
                    profile.verify_runtime(runtime)
            elif args.suite == 'grounded-answers' or args.strata:
                profile.verify_runtime(result_data['runtime'])
            if mapping and result_data['mapping']['passed'] is not True:
                raise RuntimeError('The selected contact planning mode did not verify its result')
            if args.cancel_rescan:
                stop = result_data['mapping']['cancellation']
                if (stop['first_token'] is not True or stop['browser_closed'] is not True
                        or stop['observed_non_read_requests'] != 0 or stop['scratch_removed'] is not True
                        or 'cases' in result_data):
                    raise RuntimeError('The cancellation could not be verified')
            elif args.progressive_address:
                verify_progressive(profile, native, result_data)
            elif mapping:
                if args.check_reload:
                    first = (native / 'before-reload.png').read_bytes()
                    if not first.startswith(b'\x89PNG\r\n\x1a\n') or first != (native / 'after-reload.png').read_bytes():
                        raise RuntimeError('The document replacement changed the image')
                    receipt['reload_image_sha256'] = hashlib.sha256(first).hexdigest()
                scenario = args.grouped_contacts or ('conditional' if args.conditional_entry else 'mapped')
                if args.grouped_contacts:
                    truth_file = REPO / 'apps/web_app/tests/fictional-form-vision/contact-truth.json'
                    if career:
                        key = json.loads(truth_file.with_name(f'{scenario}-truth.json').read_bytes())[scenario]
                        if args.career_date_change:
                            row = next(item for item in key['applicant'] if item[0] == '#c5')
                            key['counterexample'] = row[1:]
                            row[2] = '2020'
                    elif translated:
                        name = 'residence-nl-truth.json' if scenario == 'residence-nl' else 'residence-truth.json'
                        key = json.loads(truth_file.with_name(name).read_bytes())[scenario]
                    elif addition:
                        truth = read_rescan_key(truth_file.with_name(scenario + '-truth.json'))
                        key = {'addition': truth, 'untouched': truth['never_enter'], 'applicant': [
                            [s, truth['labels'][s], truth['profile'][truth['profile_keys'][s]]]
                            for s in truth['expanded_proposals']]}
                    else:
                        key = json.loads(truth_file.read_bytes())[scenario]
                    plan = result_data['mapping']
                    if args.cross_site:
                        scope = plan['child_scope']
                        prefix = 'waypoint-captured:' + scope['id'] + ':'
                        if (not scope['id'] or scope['id'] == scope['discovery_id']
                                or scope['origin'] != 'https://apply.example.invalid'
                                or scope['parent_blank'] is not True
                                or scope['child_verified'] != len(key['applicant'])
                                or {field['selector'] for field in plan['fields']} != {
                                    prefix + selector for selector in key['untouched'] + [a[0] for a in key['applicant']]}):
                            raise RuntimeError('Child scope or parent readback did not verify')
                        key['untouched'] = [prefix + selector for selector in key['untouched']]
                        receipt['child_scope'] = scope
                    if (plan['applicant_matches'] is not True or plan['referee_held'] is not True
                            or plan['untouched'] != key['untouched']):
                        raise RuntimeError('The repeated contact scope was not verified')
                if args.workspace_ui:
                    closed = json.loads((folder / 'pair-closed.json').read_bytes())
                    expected = ['form', 'workspace'] if args.stop_rescan else ['workspace', 'form']
                    if closed != expected:
                        raise RuntimeError('Unexpected browser cleanup order')
                    receipt['browser_close_order'] = closed
                    if receipt['ui_inputs'] != [digest(file) for file in ui_inputs]:
                        raise RuntimeError('Workspace inputs changed during review')
                    mutation_kind = scenario if args.swap_sections else None
                    if args.replace_control:
                        mutation_kind = 'control'
                    ui = result_data['ui']
                    expected_refusals = (6 if progressive else 4) if addition and not args.stop_rescan else 2
                    if args.during_history:
                        expected_refusals = 0
                    if args.pending_change and not args.recover_rescan:
                        expected_refusals = 4 if args.pending_change == 'earlier' else 2
                    if (ui['rendered']['switched'] is not True or ui['rejected_job_bindings'] != expected_refusals
                            or bool(ui.get('listing_refused')) != args.stale_listing):
                        raise RuntimeError('Missing job binding evidence')
                    if addition:
                        verify_rescan(profile, result_data, key, stopped=args.stop_rescan,
                                      change=None if args.recover_rescan else args.pending_change,
                                      recovered=args.recover_rescan)
                        if not args.stop_rescan and not progressive:
                            verify_rescan_guards(native, ui)
                    elif args.replace_career_row:
                        verify_career_refusal(native, result_data, during=args.during_history)
                        if args.during_history:
                            verify_career_reinspection(profile, result_data)
                    elif args.stale_listing:
                        if (ui['captures'] or ui['rendered']['listingStop'] is not True
                                or ui['rendered']['conflict'] != 'listing_changed'
                                or result_data['non_read_requests'] != {'Ok': 0}
                                or result_data['browser_close'] != {'Ok': None}):
                            raise RuntimeError('Missing proof of pre-entry refusal')
                    else:
                        verify_live_workspace(profile, result_data, key, mutation_kind,
                                              stopped=args.stop_closeups, worker_exit=args.exit_closeup)
                    if career:
                        verify_career(profile, ui, key, replaced=args.replace_career_row)
                        size = 390 if args.career_date_change else 1440
                        if ui['rendered']['careerLayout'] != {'width': size, 'fits': True}:
                            raise RuntimeError('Career proposal layout did not fit the requested width')
                    if translated:
                        verify_residence(plan, ui, key)
                        receipt['address_rule_holds'] = len(plan['address_rule_holds'])
                        if scenario == 'residence-nl' and (plan['address_rule_holds'] or plan['exact_candidates']):
                            raise RuntimeError('Dutch control requires independent interpretation of all fields')
                    verify_workspace_archive(native, result_data['ui']['captures'],
                                             result_data['ui'].get('viewport_hash'), inspection=(result_data['ui'], key))
                elif args.workspace_closeups:
                    rows = result_data['closeups']
                    if (result_data['stale_refused'] is not True
                            or [row['selector'] for row in rows] != [entry[0] for entry in key['applicant']]):
                        raise RuntimeError('The focused workspace controls did not verify')
                    verify_closeup_runtimes(profile, plan['runtime'], rows)
                elif [case['id'] for case in result_data['cases']] != [
                        scenario, 'counterfactual_reviewed_answer']:
                    raise RuntimeError('The selected entry and negative control cases did not run')
            if conditional or args.workspace_ui:
                # The browser, application process and model have all exited.
                # Read the saved attempt in a new process with no model configuration.
                reopen = receipt['reopen'] = {}
                check = command.copy()
                check[check.index('-TestFilter') + 1] = 'reopen_conditional_review_archive'
                fresh = {key: value for key, value in env.items()
                         if not key.upper().startswith(('SJS_STRATA_', 'WAYPOINT_NATIVE_'))}
                fresh.update(WAYPOINT_CONDITIONAL_REOPEN=str(native),
                             WAYPOINT_CONDITIONAL_DIGEST=receipt['result_sha256'])
                recovery_log = folder / 'reopen.private.log'
                run_with_private_scratch(check, fresh, recovery_log, reopen, 180, budget, reserve)
                if reopen['run']['exit_code'] or digest(result) != receipt['result_sha256']:
                    raise RuntimeError('Workspace archive recovery failed; inspect ' + str(recovery_log))
                reopen['tests'] = test_denominator(recovery_log.read_text(encoding='utf-8'), 'rust', 1)
        if frame_mode and (digest(frames) != receipt['frame_input_sha256']
                           or digest(frame_parser) != receipt['frame_parser_sha256']
                           or recorded_frame_vision(args.frame_replay, frame_focus != 'none', frame_focus == 'verified')
                           != frame_input):
            raise RuntimeError('Recorded vision inputs changed during qualification')
        if rendered_mode and digest(binary) != receipt['browser_sha256']:
            raise RuntimeError('The selected headless engine changed during qualification')
        if literal_mode and (original_literal.read_bytes() != literal_bytes
                             or digest(literal) != receipt['literal_input_sha256']):
            raise RuntimeError('Literal vision inputs changed during qualification')
        if paired_mode and (original_pair.read_bytes() != pair_bytes
                           or digest(pair) != receipt['paired_fixture_sha256']):
            raise RuntimeError('Paired vision inputs changed during qualification')
        if (source_snapshot(REPO) != receipt['sources']
                or digest(Path(__file__)) != receipt['launcher_sha256']
                or not profile.recipe_unchanged()):
            raise RuntimeError('Selected qualification source changed during the run')
        receipt['complete'] = True
    finally:
        receipt['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
