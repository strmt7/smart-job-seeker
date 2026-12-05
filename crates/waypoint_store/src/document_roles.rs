//! Small, revisioned views of saved jobs for document tools.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension, Params, Row};
use serde::{Deserialize, Serialize};
use waypoint_domain::{JobIdentityId, Sha256Digest};

const PAGE_SIZE: usize = 50;
const ROLE_FIELDS: &str =
    "j.id,j.title,j.employer,j.location,j.requisition_id,j.canonical_url,COALESCE(v.archived,0)";
const ROLE_JOIN: &str = " FROM jobs j LEFT JOIN job_visibility v ON v.job_id=j.id ";
const ROLE_ORDER: &str = " ORDER BY j.title,j.employer,j.id";
const AFTER_ROLE: &str = "(j.title,j.employer,j.id) > (?1,?2,?3)";

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentRoleArchive {
    #[default]
    All,
    Unarchived,
    Archived,
}

impl DocumentRoleArchive {
    fn condition(self) -> &'static str {
        match self {
            Self::All => "1",
            Self::Unarchived => "COALESCE(v.archived,0)=0",
            Self::Archived => "v.archived=1",
        }
    }
}

#[derive(Deserialize, Serialize)]
pub struct DocumentRoleCursor {
    revision: String,
    search: Sha256Digest,
    after: JobIdentityId,
    #[serde(default)]
    archive: DocumentRoleArchive,
}

#[derive(Serialize)]
pub struct DocumentRole {
    pub id: JobIdentityId,
    title: String,
    employer: String,
    location: String,
    requisition_id: Option<String>,
    canonical_url: Option<String>,
    archived: bool,
}

impl DocumentRole {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: Store::read_job_id(row, 0)?,
            title: row.get(1)?,
            employer: row.get(2)?,
            location: row.get(3)?,
            requisition_id: row.get(4)?,
            canonical_url: row.get(5)?,
            archived: row.get(6)?,
        })
    }
}

fn matches_role(row: &Row<'_>, text: &mut String, words: &[&str]) -> Result<bool, StoreError> {
    // Search title, employer, location, requisition, URL and ID in visible order.
    // Borrow the SQLite values and reuse the buffer for rows that do not match.
    text.clear();
    for column in [1, 2, 3, 4, 5, 0] {
        let value = row.get_ref(column)?;
        let field = value.as_str_or_null().map_err(|error| {
            StoreError::FromSqlConversionFailure(column, value.data_type(), Box::new(error))
        })?;
        if let Some(field) = field.filter(|field| !field.is_empty()) {
            text.push_str(field);
            text.push(' ');
        }
    }
    if text.is_ascii() {
        text.make_ascii_lowercase();
        return Ok(words.iter().all(|word| text.contains(word)));
    }
    let text = crate::normalize_job_search(text);
    Ok(words.iter().all(|word| text.contains(word)))
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DocumentRolePage {
    Current {
        roles: Vec<DocumentRole>,
        selected: Option<Box<DocumentRole>>,
        next: Option<DocumentRoleCursor>,
    },
    Changed,
}

impl Store {
    /// Returns the role page for the supplied search after normalization, optional cursor and
    /// selected job, across all archive states. A Changed result means the cursor is stale.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn document_roles(
        &self,
        query: &str,
        cursor: Option<&DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
    ) -> Result<DocumentRolePage, StoreError> {
        self.filtered_document_roles(query, cursor, selected, DocumentRoleArchive::All)
    }

    /// Reads a consistent role page for the search and archive filter, with optional selected job
    /// projection. Returns Changed for a mismatched revision, search, filter or missing cursor
    /// row.
    /// # Errors
    /// Reports a database query or stored-row decoding failure.
    pub fn filtered_document_roles(
        &self,
        query: &str,
        cursor: Option<&DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
        archive: DocumentRoleArchive,
    ) -> Result<DocumentRolePage, StoreError> {
        self.read_snapshot(|| {
            let revision: String = self.conn.query_row(
                "SELECT value FROM meta WHERE key='document_role_revision'",
                [],
                |row| row.get(0),
            )?;
            let query = crate::normalize_job_search(query);
            let words: Vec<_> = query.split_whitespace().collect();
            let search = Sha256Digest::of(&words.join(" "));
            let selection = |id: &JobIdentityId| {
                self.conn
                    .query_row(
                        &format!("SELECT {ROLE_FIELDS}{ROLE_JOIN}WHERE j.id=?1"),
                        [id.as_str()],
                        DocumentRole::read,
                    )
                    .optional()
            };
            let roles = if let Some(cursor) = cursor {
                if cursor.revision != revision
                    || cursor.search != search
                    || cursor.archive != archive
                {
                    return Ok(DocumentRolePage::Changed);
                }
                let Some(after) = selection(&cursor.after)? else {
                    return Ok(DocumentRolePage::Changed);
                };
                self.read_document_role_page(
                    AFTER_ROLE,
                    params![after.title, after.employer, after.id.as_str()],
                    &words,
                    archive,
                )?
            } else {
                self.read_document_role_page("1", [], &words, archive)?
            };
            let (roles, next) = roles;
            Ok(DocumentRolePage::Current {
                roles,
                next: next.map(|after| DocumentRoleCursor {
                    revision,
                    search,
                    after,
                    archive,
                }),
                selected: selected.map(selection).transpose()?.flatten().map(Box::new),
            })
        })
    }

    fn read_document_role_page(
        &self,
        bound: &str,
        parameters: impl Params,
        words: &[&str],
        archive: DocumentRoleArchive,
    ) -> Result<(Vec<DocumentRole>, Option<JobIdentityId>), StoreError> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT {ROLE_FIELDS}{ROLE_JOIN}WHERE {bound} AND {}{ROLE_ORDER}",
            archive.condition(),
        ))?;
        let mut cursor = statement.query(parameters)?;
        let mut roles = Vec::with_capacity(PAGE_SIZE);
        let mut search_text = String::new();
        while let Some(row) = cursor.next()? {
            if !words.is_empty() && !matches_role(row, &mut search_text, words)? {
                continue;
            }
            if roles.len() == PAGE_SIZE {
                let after = roles.last().map(|role: &DocumentRole| role.id.clone());
                return Ok((roles, after));
            }
            roles.push(DocumentRole::read(row)?);
        }
        Ok((roles, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_support::job;

    fn current(
        page: DocumentRolePage,
    ) -> (
        Vec<DocumentRole>,
        Option<DocumentRole>,
        Option<DocumentRoleCursor>,
    ) {
        let DocumentRolePage::Current {
            roles,
            selected,
            next,
        } = page
        else {
            panic!("expected a current page")
        };
        (roles, selected.map(|role| *role), next)
    }

    #[test]
    fn paging_keeps_selected_archived_roles_and_refuses_a_changed_generation() {
        let mut store = Store::in_memory().unwrap();
        let mut all = Vec::new();
        for i in 0..103 {
            let mut item = job(&format!("role-{i:03}"));
            item.title = format!("Fictional role {}", i / 4);
            item.location = if i == 102 {
                "Montréal".into()
            } else {
                "Zürich".into()
            };
            store.upsert_job(&item).unwrap();
            all.push(item);
        }
        all.sort_by(|a, b| {
            (&a.title, &a.employer, a.id.as_str()).cmp(&(&b.title, &b.employer, b.id.as_str()))
        });
        let selected = JobIdentityId::new("role-102").unwrap();
        store.set_job_visibility(&selected, true, 0).unwrap();
        let (page, selection, cursor) =
            current(store.document_roles("", None, Some(&selected)).unwrap());
        assert_eq!(
            page.iter().map(|r| &r.id).collect::<Vec<_>>(),
            all[..50].iter().map(|r| &r.id).collect::<Vec<_>>()
        );
        assert_eq!(selection.filter(|r| r.archived).unwrap().id, selected);
        let cursor = cursor.unwrap();
        let (page, _, next) = current(store.document_roles("", Some(&cursor), None).unwrap());
        assert_eq!(
            page.iter().map(|r| &r.id).collect::<Vec<_>>(),
            all[50..100].iter().map(|r| &r.id).collect::<Vec<_>>()
        );
        let (page, _, end) = current(store.document_roles("", next.as_ref(), None).unwrap());
        assert_eq!(page.len(), 3);
        assert!(end.is_none());
        assert!(matches!(
            store.document_roles("role", Some(&cursor), None).unwrap(),
            DocumentRolePage::Changed
        ));
        assert!(matches!(
            store
                .filtered_document_roles("", Some(&cursor), None, DocumentRoleArchive::Archived)
                .unwrap(),
            DocumentRolePage::Changed
        ));
        let (page, selection, _) = current(
            store
                .filtered_document_roles("", None, Some(&selected), DocumentRoleArchive::Unarchived)
                .unwrap(),
        );
        assert_eq!(page.len(), PAGE_SIZE);
        assert!(page.iter().all(|role| !role.archived));
        assert_eq!(selection.unwrap().id, selected);
        let (page, _, next) = current(
            store
                .filtered_document_roles("", None, None, DocumentRoleArchive::Archived)
                .unwrap(),
        );
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id, selected);
        assert!(next.is_none());
        let (page, selection, _) = current(
            store
                .document_roles("Montre\u{301}al role-102", None, Some(&selected))
                .unwrap(),
        );
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id, selected);
        assert!(selection.unwrap().archived);
        store.set_job_visibility(&selected, false, 1).unwrap();
        assert!(matches!(
            store
                .document_roles("", Some(&cursor), Some(&selected))
                .unwrap(),
            DocumentRolePage::Changed
        ));
        let (page, selection, _) = current(
            store
                .document_roles("missing", None, Some(&selected))
                .unwrap(),
        );
        assert!(page.is_empty());
        assert!(!selection.unwrap().archived);
    }
}
