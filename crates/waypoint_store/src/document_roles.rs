//! Small, revisioned views of saved jobs for document tools.
use crate::{Store, StoreError};
use rusqlite::{params, OptionalExtension, Params, Row};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use waypoint_domain::{JobIdentityId, Sha256Digest};

const PAGE_SIZE: usize = 50;
const ROLE_FIELDS: &str =
    "j.id,j.title,j.employer,j.location,j.requisition_id,j.canonical_url,COALESCE(v.archived,0)";
const ROLE_JOIN: &str = " FROM jobs j LEFT JOIN job_visibility v ON v.job_id=j.id ";
const ROLE_ORDER: &str = " ORDER BY j.title,j.employer,j.id";
const AFTER_ROLE: &str = "WHERE (j.title,j.employer,j.id) > (?1,?2,?3)";

#[derive(Deserialize, Serialize)]
pub struct DocumentRoleCursor {
    revision: String,
    search: Sha256Digest,
    after: JobIdentityId,
}

#[derive(Serialize)]
pub struct DocumentRole {
    pub id: JobIdentityId,
    title: String,
    employer: String,
    location: String,
    requisition_id: Option<String>,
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
            archived: row.get(6)?,
        })
    }

    fn matches(&self, canonical_url: &str, words: &[&str]) -> bool {
        let fields = [
            self.title.as_str(),
            self.employer.as_str(),
            self.location.as_str(),
            self.requisition_id.as_deref().unwrap_or_default(),
            canonical_url,
            self.id.as_str(),
        ];
        let mut text = String::new();
        for field in fields.into_iter().filter(|field| !field.is_empty()) {
            text.push_str(field);
            text.push(' ');
        }
        let text = normalized(&text);
        words.iter().all(|word| text.contains(word))
    }
}

fn normalized(value: &str) -> String {
    if value.is_ascii() {
        value.to_ascii_lowercase()
    } else {
        value.nfc().collect::<String>().to_lowercase()
    }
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
    pub fn document_roles(
        &self,
        query: &str,
        cursor: Option<&DocumentRoleCursor>,
        selected: Option<&JobIdentityId>,
    ) -> Result<DocumentRolePage, StoreError> {
        self.read_snapshot(|| {
            let revision: String = self.conn.query_row(
                "SELECT value FROM meta WHERE key='document_role_revision'",
                [],
                |row| row.get(0),
            )?;
            let query = normalized(query);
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
                if cursor.revision != revision || cursor.search != search {
                    return Ok(DocumentRolePage::Changed);
                }
                let Some(after) = selection(&cursor.after)? else {
                    return Ok(DocumentRolePage::Changed);
                };
                self.read_document_role_page(
                    AFTER_ROLE,
                    params![after.title, after.employer, after.id.as_str()],
                    &words,
                )?
            } else {
                self.read_document_role_page("", [], &words)?
            };
            let (roles, next) = roles;
            Ok(DocumentRolePage::Current {
                roles,
                next: next.map(|after| DocumentRoleCursor {
                    revision,
                    search,
                    after,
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
    ) -> Result<(Vec<DocumentRole>, Option<JobIdentityId>), StoreError> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT {ROLE_FIELDS}{ROLE_JOIN}{bound}{ROLE_ORDER}",
        ))?;
        let mut cursor = statement.query(parameters)?;
        let mut roles = Vec::with_capacity(PAGE_SIZE);
        while let Some(row) = cursor.next()? {
            let role = DocumentRole::read(row)?;
            if !words.is_empty()
                && !role.matches(
                    row.get::<_, Option<String>>(5)?
                        .as_deref()
                        .unwrap_or_default(),
                    words,
                )
            {
                continue;
            }
            if roles.len() == PAGE_SIZE {
                let after = roles.last().map(|role: &DocumentRole| role.id.clone());
                return Ok((roles, after));
            }
            roles.push(role);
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
