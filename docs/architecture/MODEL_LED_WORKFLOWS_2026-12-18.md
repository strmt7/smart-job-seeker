# Model-led application workflows, 18 December 2026

## Decision and evidence

Keep a single local planner responsible for choosing the next useful action.
Start in isolated recorded rehearsals. Compare with the existing controller
before replacing it. As of 26 December, the [first opt-in experiment](../g1/FORM_REHEARSAL_2026-12-26.md)
lets the model choose a complete order of eligible fields or defer the view.
The default controller still orders fields in `apps/web_app/src/recorded_preview.rs`,
prioritizes an open dropdown and skips ambiguous duplicate labels. The model assists with
interpretation, mapping and visual checks. A successful model answer alone
cannot establish that the browser retained a value.

[Current observations](../g1/QWEN_RUNTIME_2026-12-18.md#mixed-review-and-attachment-retention)
include a correct manual stop, a successful English retry and an ungraded
Greek retry. The static review fixture displays predetermined values.
The native input witness is therefore essential. Capture the rendered
review and retained input separately even when both agree.

## What changes the design

These public descriptions establish advertised workflows. They give no
matched completion rates or access to proprietary implementations.

| Evidence | Decision for Smart Jobseeker |
| --- | --- |
| [Simplify](https://simplify.jobs/ai-auto-apply), [LoopCV](https://www.loopcv.pro/autoapply/) and [AIApply](https://support.aiapply.co/en/articles/14216708-how-auto-apply-works) offer automation beyond individual field entry. | Measure the entire journey from discovery to a verified review packet. Count duplicate jobs and lost constraints as failures. |
| [Jobright](https://jobright.ai/tools/ai-job-apply) describes user review and submission. [Indeed](https://www.indeed.com/news/releases/indeed-tests-apply-for-me-job-search?co=US) reports pausing automatic mode following feedback. | Keep an inspectable packet with answer sources, changes and unresolved questions. Rehearsals have no send capability. |
| [Huntr](https://huntr.co/product/job-application-autofill), [Careerflow](https://help.careerflow.ai/en/articles/10008754-using-the-autofill-feature) and [JobCopilot](https://jobcopilot.com/chrome-extension/) describe profile-based reuse. [Teal](https://help.tealhq.com/en/articles/9524931-bookmarking-a-job) and [Jobscan](https://www.jobscan.co/job-tracker) connect jobs to tracking. | Preserve source identity, profile revision and answer history across sessions. A correction invalidates affected pending artifacts and approvals. |
| [JobSpy](https://github.com/speedyapply/JobSpy/blob/main/README.md) aggregates boards. [Job-Ops](https://github.com/dakheera47/Job-Ops) provides a self-hosted pipeline. | Keep interchangeable discovery tools behind source permissions. Let the model revise searches when coverage is poor. Verify opening status and deduplicate before drafting. |
| [auto-apply](https://github.com/ilyakarakotov/auto-apply) and [ApplyPilot](https://github.com/iknalos/ApplyPilot) illustrate agent and platform-specific approaches. [Hacker News](https://news.ycombinator.com/item?id=50282574) discusses ATS tooling. [Applicant reports](https://www.reddit.com/r/recruitinghell/comments/1qlm5xh/i_hate_filling_details_in_this/) describe repeated entry across employer accounts. | Evaluate unseen employers on familiar systems separately from unseen systems. Preserve repeat-group ownership and account boundaries. Treat anecdotes as test ideas. |

## Proposed control flow

```mermaid
flowchart TD
    G[Goal and current candidate revision] --> P[Local planner]
    O[Page image, frame tree, native state and previous outcomes] --> P
    P --> D{Proposed action with evidence references}
    D --> R[Request another observation]
    R --> O
    D --> B{Current capability, scope and facts valid?}
    B -->|stale| O
    B -->|permitted| A[Execute one reversible action in isolated replay]
    A --> V[Compare rendered and native state]
    V --> J[Record outcome and changed facts]
    J --> O
    D --> H[Request review with unresolved evidence]
    D --> F[Propose completion]
    F --> C{Independent packet check}
    C -->|missing or conflicting| H
    C -->|complete| T[Prepared packet]
```

## Ordered implementation and rollback

1. **Instrument the current path.** Record an observation ID derived from
   frame, document revision and image digest. Separate input tokens, output
   budget, actual generation, stop reason, remaining deadline and worker
   failures. Reproduce the Greek length stop on frozen bytes. Check whether
   reasoning repeated, response parsing failed or evidence was unavailable
   before changing budgets. Retain the first failed run in the denominator.
2. **Shadow decisions.** Give the model the full view, scoped field and
   candidate fact references, verified outcomes, missing evidence and allowed
   actions. Ask for the next action, its target and expected observable
   change. Let it choose order, defer a field, request detail or stop.
   Keep the visual transcription independent of expected answers. Compare
   proposals to observed outcomes without executing them. Reject stale or
   invented IDs. Exercise duplicate labels, translations, detached frames,
   invalid responses and changed files.
3. **Isolated execution.** Reuse the current browser operations, journal
   and attachment checks. Resolve references immediately before acting.
   Reobserve after each change. Cycle detection uses observation, proposed
   effect and result so a changed form permits recovery. A repeated action
   without new evidence returns a precise review reason. Never grant a raw
   script, arbitrary network write, login, CAPTCHA or delivery operation.
   On restart reobserve before resuming. Keep the existing path selectable
   for comparison and rollback without replaying prior actions.
4. **Expand by capability.** Use the same proposal and result protocol
   for anonymous search, listing inspection, matching, document preparation
   and review. Keep private candidate facts out of search. Apply evidence
   checks to requirements, salary, language, sponsorship and each generated
   claim. Require PDF readback and rendered inspection. Surface the job,
   last verified stage, changed artifacts and next decision in the workspace.
5. **Evaluate learning separately.** Begin with fictional failures paired
   with independently verified corrections. Store scoped, revocable hints
   locally. Exclude credentials, sensitive answers and raw applicant data.
   Split by employer and template family before generating variants. Test
   retrieval against no retrieval and misleading hints. Only then consider
   versioned training with documented rights, held-out gains, a compatible
   loader and rollback. A [Strata adapter request](https://github.com/Niko1221/Strata/issues/8232)
   does not verify support on the installed pack. No fine-tuning is claimed.

## Promotion evidence

Freeze the model, sampler, runtime, browser, inputs and grading rules.
Alternate controller order on the same fixtures, then evaluate once on
independent families. Report complete correct packets per eligible start,
correct manual stops per intentional wall, false completions, unsupported
claims, interventions, wrong fields, runtime failures, memory peaks and
elapsed time. Break down by language, family and control type. Count
timeouts and malformed responses. Preserve exact paired outcomes and
confidence intervals. Separate retries from first attempts. Reject promotion
on new false completions, authorization regressions or cross-owner writes.
Keep incomplete or underpowered comparisons explicitly inconclusive.
A claim of superiority requires matched independent evidence.
