//! Memory observations for the owned Windows model process tree.

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct RuntimeMemory {
    pub(crate) job_commit_limit_bytes: u64,
    pub(crate) peak_job_commit_bytes: Option<u64>,
    pub(crate) minimum_sampled_host_free_bytes: u64,
    pub(crate) host_reserve_bytes: u64,
    pub(crate) host_sample_count: u32,
}
