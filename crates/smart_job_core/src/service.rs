use crate::domain::{JobOpportunity, UserProfile};
use crate::pipeline::{rank_jobs, RankedJob};
use crate::repository::{JobRepository, ProfileRepository, RepositoryError, RepositoryResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    MissingProfile,
    Repository(RepositoryError),
}

pub struct JobSeekerService<R> {
    repo: R,
}

impl<R> JobSeekerService<R>
where
    R: JobRepository + ProfileRepository,
{
    /// Creates the earlier ranking service owning the supplied `repo`.
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    /// Replaces the repository's job collection with `jobs`.
    /// # Errors
    /// Propagates repository storage/serialization failure.
    pub fn replace_jobs(&mut self, jobs: Vec<JobOpportunity>) -> RepositoryResult<()> {
        self.repo.replace_jobs(jobs)
    }

    /// Stores the supplied `profile` through this repository.
    /// # Errors
    /// Propagates repository storage/serialization failure.
    pub fn set_profile(&mut self, profile: UserProfile) -> RepositoryResult<()> {
        self.repo.set_profile(profile)
    }

    /// Loads the profile and jobs and returns at most `limit` earlier ranked
    /// recommendations. No current workspace hard-constraint filtering is implied.
    /// # Errors
    /// Reports a missing profile or repository read failure.
    pub fn ranked_shortlist(&self, limit: usize) -> Result<Vec<RankedJob>, ServiceError> {
        let profile = self
            .repo
            .profile()
            .map_err(ServiceError::Repository)?
            .ok_or(ServiceError::MissingProfile)?;

        let jobs = self.repo.all_jobs().map_err(ServiceError::Repository)?;

        let mut ranked = rank_jobs(&profile, &jobs);
        ranked.truncate(limit);
        Ok(ranked)
    }

    /// Consumes the service and returns its owned repository.
    pub fn into_inner(self) -> R {
        self.repo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{JobOpportunity, UserProfile};
    use crate::repository::InMemoryRepository;

    #[test]
    fn returns_error_without_profile() {
        let mut service = JobSeekerService::new(InMemoryRepository::new());
        service
            .replace_jobs(vec![JobOpportunity::new(
                "1",
                "Rust Engineer",
                "A",
                "Seattle",
                false,
                vec!["rust"],
            )])
            .expect("jobs stored");

        let result = service.ranked_shortlist(5);
        assert_eq!(result, Err(ServiceError::MissingProfile));
    }

    #[test]
    fn returns_ranked_shortlist_with_limit() {
        let mut service = JobSeekerService::new(InMemoryRepository::new());
        service
            .set_profile(UserProfile::new(
                vec!["rust", "sql"],
                vec!["seattle"],
                false,
            ))
            .expect("profile stored");
        service
            .replace_jobs(vec![
                JobOpportunity::new(
                    "a",
                    "Rust Platform",
                    "A",
                    "Seattle",
                    false,
                    vec!["rust", "sql"],
                ),
                JobOpportunity::new("b", "Frontend", "B", "Remote", true, vec!["react"]),
                JobOpportunity::new("c", "Ops", "C", "Austin", false, vec!["terraform"]),
            ])
            .expect("jobs stored");

        let ranked = service.ranked_shortlist(2).expect("shortlist");

        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].job.id, "a");
        assert!(ranked[0].recommendation.score >= ranked[1].recommendation.score);
    }
}
