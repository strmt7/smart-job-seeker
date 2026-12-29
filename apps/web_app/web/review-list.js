// The workspace owns the list. A tab may display a snapshot or request an
// edit, but a stale tab must never overwrite a newer selection.
'use strict';
function reviewListClient(read, write, labels) {
  const path = '/api/jobs/review-list';
  const validIds = ids => Array.isArray(ids) && ids.length <= 20
    && ids.every(id => typeof id === 'string' && id.trim() && id.length <= 200)
    && new Set(ids).size === ids.length;

  function parse(result) {
    const jobs = result?.jobs;
    if (typeof result?.revision !== 'string' || !/^(0|[1-9]\d{0,18})$/.test(result.revision)
        || !Array.isArray(jobs) || !validIds(jobs.map(job => job?.id))
        || jobs.some(job => !labels.has(job.status)
          || (job.inspection_bound !== undefined && typeof job.inspection_bound !== 'boolean') || (job.status !== 'missing'
          && [job.title, job.employer, job.location].some(value => typeof value !== 'string')))) {
      throw new Error('The saved review list could not be verified.');
    }
    return {jobs, revision: result.revision, ids: jobs.map(job => job.id)};
  }
  const load = async () => parse(await read(path, {}));

  async function save(revision, ids) {
    if (!validIds(ids) || typeof revision !== 'string') throw new Error('Refresh the review list first.');
    const requested = [...ids];
    let response;
    try {
      response = parse(await write(path + '/save', {revision, ids: requested}));
    } catch (error) {
      // Reconcile a lost acknowledgement by reading once. Never replay a
      // write or assume that a conflict means this tab's request succeeded.
      if (error.httpStatus) throw error;
      response = await load();
    }
    if (response.revision === revision || requested.length !== response.ids.length
        || requested.some((id, i) => response.ids[i] !== id)) {
      throw new Error('The saved list differs from your selection. Check it before continuing.');
    }
    return response;
  }

  async function advance({job, task}) {
    return parse(await write(path + '/advance', {id: job, task}));
  }

  function legacy(storage) {
    try {
      const ids = JSON.parse((storage ?? sessionStorage).getItem('waypoint-review-queue'));
      return validIds(ids) ? ids : [];
    } catch (_) { return []; }
  }
  return {load, save, advance, legacy};
}

if (typeof module !== 'undefined') module.exports = {reviewListClient};
