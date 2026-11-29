use std::{collections::HashMap, path::Path, time::Duration};

use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Row, params, params_from_iter, types::Value,
};
use thiserror::Error;

use crate::{
    models::*,
    normalize::{natural_cmp, normalize_text, normalized_or, optional_normalized},
};

#[derive(Debug, Error)]
pub enum CatalogueError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, CatalogueError>;

pub struct CatalogueStore {
    conn: Connection,
}

impl CatalogueStore {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(3))?;
        conn.execute_batch("PRAGMA query_only = true;")?;
        Ok(Self { conn })
    }

    pub fn from_connection_for_tests(conn: Connection) -> Result<Self> {
        conn.execute_batch("PRAGMA query_only = true;")?;
        Ok(Self { conn })
    }

    pub fn summary(&self) -> Result<CatalogueSummary> {
        let total_items: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM media", [], |r| r.get(0))?;
        let audio_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM media WHERE LOWER(type) = 'audio'",
            [],
            |r| r.get(0),
        )?;
        let video_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM media WHERE LOWER(type) = 'video'",
            [],
            |r| r.get(0),
        )?;
        let ebook_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM media WHERE LOWER(type) = 'ebook'",
            [],
            |r| r.get(0),
        )?;
        let teacher_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM teachers", [], |r| r.get(0))?;
        let collection_count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM collections", [], |r| r.get(0))?;
        Ok(CatalogueSummary {
            total_items,
            audio_count,
            video_count,
            ebook_count,
            teacher_count,
            collection_count,
        })
    }

    pub fn teachers(&self, filter: Option<&str>) -> Result<Vec<Teacher>> {
        let query = filter.map(normalize_text).unwrap_or_default();
        let mut stmt = if query.is_empty() {
            self.conn.prepare(
                "SELECT t.id, t.name, t.name_myanmar, COUNT(m.id) AS talk_count
                 FROM teachers t LEFT JOIN media m ON m.teacher_id = t.id
                 GROUP BY t.id HAVING talk_count > 0",
            )?
        } else {
            self.conn.prepare(
                "SELECT t.id, t.name, t.name_myanmar, COUNT(m.id) AS talk_count
                 FROM teachers t LEFT JOIN media m ON m.teacher_id = t.id
                 WHERE LOWER(t.name) LIKE LOWER(?1) OR LOWER(COALESCE(t.name_myanmar, '')) LIKE LOWER(?1)
                 GROUP BY t.id HAVING talk_count > 0",
            )?
        };
        let mut teachers: Vec<Teacher> = if query.is_empty() {
            stmt.query_map([], map_teacher)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        } else {
            stmt.query_map([format!("%{query}%")], map_teacher)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        teachers.sort_by(|a, b| {
            featured_rank(a.id)
                .cmp(&featured_rank(b.id))
                .then_with(|| b.talk_count.cmp(&a.talk_count))
                .then_with(|| natural_cmp(&a.name, &b.name))
        });
        Ok(teachers)
    }

    pub fn featured_teachers(&self) -> Result<Vec<Teacher>> {
        Ok(self
            .teachers(None)?
            .into_iter()
            .filter(|t| t.is_featured)
            .collect())
    }

    pub fn teacher_detail(&self, teacher_id: i64) -> Result<Option<TeacherDetail>> {
        let row = self
            .conn
            .query_row(
                "SELECT t.id, t.name, t.name_myanmar, t.title, t.description,
                    (SELECT COUNT(*) FROM media m WHERE m.teacher_id = t.id) AS talk_count
             FROM teachers t WHERE t.id = ?1",
                [teacher_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        normalized_or(&r.get::<_, String>(1)?, "Unknown Teacher"),
                        optional_normalized(r.get(2)?),
                        optional_normalized(r.get(3)?),
                        optional_normalized(r.get(4)?),
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, name, name_myanmar, title, description, talk_count)) = row else {
            return Ok(None);
        };

        let mut col_stmt = self.conn.prepare(
            "SELECT c.id, c.name, c.teacher_id, COALESCE(t.name, ''), COUNT(mc.media_id) AS talk_count
             FROM collections c LEFT JOIN teachers t ON t.id = c.teacher_id
             LEFT JOIN media_collections mc ON mc.collection_id = c.id
             WHERE c.teacher_id = ?1 GROUP BY c.id HAVING talk_count > 0",
        )?;
        let mut collections: Vec<Collection> = col_stmt
            .query_map([teacher_id], map_collection)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        collections.sort_by(|a, b| natural_cmp(&a.name, &b.name));

        let mut talk_stmt = self.conn.prepare(
            "SELECT m.id, m.title, m.title_myanmar, COALESCE(m.format, ''), m.language, m.url,
                    m.file_size, m.duration, m.date_recorded, m.location, m.teacher_id, COALESCE(t.name, ''), m.type
             FROM media m LEFT JOIN teachers t ON t.id = m.teacher_id
             WHERE m.teacher_id = ?1 ORDER BY m.id ASC LIMIT 200",
        )?;
        let mut top_talks: Vec<Talk> = talk_stmt
            .query_map([teacher_id], map_talk)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        top_talks.sort_by(|a, b| natural_cmp(&a.title, &b.title));

        Ok(Some(TeacherDetail {
            id,
            name,
            name_myanmar,
            title,
            description,
            talk_count,
            is_featured: is_featured_teacher(id),
            collections,
            top_talks,
        }))
    }

    pub fn collections(
        &self,
        filter: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Collection>> {
        let query = filter.map(normalize_text).unwrap_or_default();
        let limit = limit.clamp(1, 500);
        let offset = offset.max(0);
        let mut stmt = if query.is_empty() {
            self.conn.prepare(
                "SELECT c.id, c.name, c.teacher_id, COALESCE(t.name, ''), COUNT(mc.media_id) AS talk_count
                 FROM collections c LEFT JOIN teachers t ON t.id = c.teacher_id
                 LEFT JOIN media_collections mc ON mc.collection_id = c.id
                 GROUP BY c.id HAVING talk_count > 0 ORDER BY talk_count DESC, c.id ASC LIMIT ?1 OFFSET ?2",
            )?
        } else {
            self.conn.prepare(
                "SELECT c.id, c.name, c.teacher_id, COALESCE(t.name, ''), COUNT(mc.media_id) AS talk_count
                 FROM collections c LEFT JOIN teachers t ON t.id = c.teacher_id
                 LEFT JOIN media_collections mc ON mc.collection_id = c.id
                 WHERE LOWER(c.name) LIKE LOWER(?1) OR LOWER(COALESCE(t.name, '')) LIKE LOWER(?1)
                 GROUP BY c.id HAVING talk_count > 0 ORDER BY talk_count DESC, c.id ASC LIMIT ?2 OFFSET ?3",
            )?
        };
        let items = if query.is_empty() {
            stmt.query_map(params![limit, offset], map_collection)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        } else {
            stmt.query_map(params![format!("%{query}%"), limit, offset], map_collection)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        Ok(items)
    }

    pub fn collection_detail(&self, collection_id: i64) -> Result<Option<CollectionDetail>> {
        let header = self
            .conn
            .query_row(
                "SELECT c.id, c.name, c.description, c.teacher_id, COALESCE(t.name, '')
             FROM collections c LEFT JOIN teachers t ON t.id = c.teacher_id WHERE c.id = ?1",
                [collection_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        normalized_or(&r.get::<_, String>(1)?, "Untitled Collection"),
                        optional_normalized(r.get(2)?),
                        r.get::<_, Option<i64>>(3)?,
                        normalized_or(&r.get::<_, String>(4)?, "Various Teachers"),
                    ))
                },
            )
            .optional()?;
        let Some((id, name, description, teacher_id, teacher_name)) = header else {
            return Ok(None);
        };

        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.title, m.title_myanmar, COALESCE(m.format, ''), m.language, m.url,
                    m.file_size, m.duration, m.date_recorded, m.location, m.teacher_id, COALESCE(t.name, ''), m.type,
                    COALESCE(mc.track_number, 0)
             FROM media_collections mc INNER JOIN media m ON m.id = mc.media_id
             LEFT JOIN teachers t ON t.id = m.teacher_id WHERE mc.collection_id = ?1
             ORDER BY mc.track_number ASC, m.id ASC",
        )?;
        let mut rows: Vec<(i64, Talk)> = stmt
            .query_map([collection_id], |r| {
                Ok((r.get::<_, i64>(13)?, map_talk(r)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.iter().any(|(num, _)| *num > 0) {
            rows.sort_by(|(an, at), (bn, bt)| {
                an.cmp(bn).then_with(|| natural_cmp(&at.title, &bt.title))
            });
        } else {
            rows.sort_by(|(_, at), (_, bt)| natural_cmp(&at.title, &bt.title));
        }
        let tracks: Vec<Talk> = rows.into_iter().map(|(_, t)| t).collect();
        let talk_count = tracks.len() as i64;
        Ok(Some(CollectionDetail {
            id,
            name,
            description,
            teacher_id,
            teacher_name,
            talk_count,
            tracks,
        }))
    }

    pub fn search_media(&self, query: &SearchQuery) -> Result<SearchPage> {
        let mut clauses: Vec<String> = Vec::new();
        let mut bind_values: Vec<Value> = Vec::new();
        if let Some(kind_str) = query.kind.db_value() {
            clauses.push("LOWER(m.type) = ?".to_string());
            bind_values.push(Value::Text(kind_str.to_string()));
        }
        if let Some(lang) = query
            .language
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let lower_lang = lang.to_ascii_lowercase();
            let normalized_lang = match lower_lang.as_str() {
                "en" | "en-us" | "english" => "english",
                "my" | "my-mm" | "myanmar" => "myanmar",
                other => other,
            };
            clauses.push("LOWER(m.language) = LOWER(?)".to_string());
            bind_values.push(Value::Text(normalized_lang.to_string()));
        }
        if let Some(tid) = query.teacher_id {
            clauses.push("m.teacher_id = ?".to_string());
            bind_values.push(Value::Integer(tid));
        }
        if let Some(cid) = query.category_id {
            clauses.push("m.category_id = ?".to_string());
            bind_values.push(Value::Integer(cid));
        }
        let cleaned = normalize_text(&query.text);
        if !cleaned.is_empty() {
            let pattern = format!("%{cleaned}%");
            clauses.push("(LOWER(m.title) LIKE LOWER(?) OR LOWER(COALESCE(m.title_myanmar, '')) LIKE LOWER(?) OR LOWER(COALESCE(t.name, '')) LIKE LOWER(?))".to_string());
            bind_values.push(Value::Text(pattern.clone()));
            bind_values.push(Value::Text(pattern.clone()));
            bind_values.push(Value::Text(pattern));
        }
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let count_sql = format!(
            "SELECT COUNT(*) FROM media m LEFT JOIN teachers t ON t.id = m.teacher_id {where_sql}"
        );
        let total: i64 =
            self.conn
                .query_row(&count_sql, params_from_iter(bind_values.iter()), |r| {
                    r.get(0)
                })?;

        let limit = if query.limit <= 0 {
            100
        } else {
            query.limit.min(500)
        };
        let offset = query.offset.max(0);
        let mut list_values = bind_values;
        list_values.push(Value::Integer(limit));
        list_values.push(Value::Integer(offset));

        let list_sql = format!(
            "SELECT m.id, m.title, m.title_myanmar, COALESCE(m.format, ''), m.language, m.url,
                    m.file_size, m.duration, m.date_recorded, m.location, m.teacher_id, COALESCE(t.name, ''), m.type
             FROM media m LEFT JOIN teachers t ON t.id = m.teacher_id {where_sql}
             ORDER BY m.id ASC LIMIT ? OFFSET ?"
        );
        let mut stmt = self.conn.prepare(&list_sql)?;
        let items = stmt
            .query_map(params_from_iter(list_values.iter()), map_talk)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(SearchPage { items, total })
    }

    pub fn get_talk(&self, talk_id: i64) -> Result<Option<Talk>> {
        self.conn.query_row(
            "SELECT m.id, m.title, m.title_myanmar, COALESCE(m.format, ''), m.language, m.url,
                    m.file_size, m.duration, m.date_recorded, m.location, m.teacher_id, COALESCE(t.name, ''), m.type
             FROM media m LEFT JOIN teachers t ON t.id = m.teacher_id WHERE m.id = ?1",
            [talk_id],
            map_talk,
        ).optional().map_err(CatalogueError::from)
    }

    pub fn get_talks_by_ids(&self, ids: &[i64]) -> Result<Vec<Talk>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; ids.len()].join(", ");
        let sql = format!(
            "SELECT m.id, m.title, m.title_myanmar, COALESCE(m.format, ''), m.language, m.url,
                    m.file_size, m.duration, m.date_recorded, m.location, m.teacher_id, COALESCE(t.name, ''), m.type
             FROM media m LEFT JOIN teachers t ON t.id = m.teacher_id WHERE m.id IN ({placeholders})"
        );
        let values: Vec<Value> = ids.iter().map(|&id| Value::Integer(id)).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map(params_from_iter(values.iter()), map_talk)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let by_id: HashMap<i64, Talk> = rows.into_iter().map(|t| (t.id, t)).collect();
        Ok(ids.iter().filter_map(|id| by_id.get(id).cloned()).collect())
    }

    pub fn quick_search(&self, raw_query: &str, per_group: i64) -> Result<QuickSearchResults> {
        let cleaned = normalize_text(raw_query);
        let limit = per_group.clamp(1, 20);
        if cleaned.is_empty() {
            return Ok(QuickSearchResults {
                teachers: self
                    .featured_teachers()?
                    .into_iter()
                    .take(limit as usize)
                    .collect(),
                collections: self.collections(None, limit, 0)?,
                talks: Vec::new(),
            });
        }
        Ok(QuickSearchResults {
            teachers: self
                .teachers(Some(&cleaned))?
                .into_iter()
                .take(limit as usize)
                .collect(),
            collections: self.collections(Some(&cleaned), limit, 0)?,
            talks: self
                .search_media(&SearchQuery {
                    text: cleaned,
                    limit,
                    ..Default::default()
                })?
                .items,
        })
    }
}

fn map_teacher(row: &Row<'_>) -> rusqlite::Result<Teacher> {
    let id: i64 = row.get(0)?;
    Ok(Teacher {
        id,
        name: normalized_or(&row.get::<_, String>(1)?, "Unknown Teacher"),
        name_myanmar: optional_normalized(row.get(2)?),
        talk_count: row.get(3)?,
        is_featured: is_featured_teacher(id),
    })
}

fn map_collection(row: &Row<'_>) -> rusqlite::Result<Collection> {
    Ok(Collection {
        id: row.get(0)?,
        name: normalized_or(&row.get::<_, String>(1)?, "Untitled Collection"),
        teacher_id: row.get(2)?,
        teacher_name: normalized_or(&row.get::<_, String>(3)?, "Various Teachers"),
        talk_count: row.get(4)?,
    })
}

fn map_talk(row: &Row<'_>) -> rusqlite::Result<Talk> {
    Ok(Talk {
        id: row.get(0)?,
        title: normalized_or(&row.get::<_, String>(1)?, "Untitled Talk"),
        title_myanmar: optional_normalized(row.get(2)?),
        format: normalize_text(&row.get::<_, String>(3)?),
        language: normalized_or(&row.get::<_, String>(4)?, "my"),
        url: row.get::<_, String>(5)?.trim().to_string(),
        file_size: row.get(6)?,
        duration: optional_normalized(row.get(7)?),
        date_recorded: optional_normalized(row.get(8)?),
        location: optional_normalized(row.get(9)?),
        teacher_id: row.get(10)?,
        teacher_name: normalized_or(&row.get::<_, String>(11)?, "Unknown Teacher"),
        media_type: normalize_text(&row.get::<_, String>(12)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalogue_is_readonly_and_queryable() {
        let db = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/dhamma.db");
        if !db.is_file() {
            return;
        }
        let store = CatalogueStore::open(&db).expect("open bundled catalogue");
        let summary = store.summary().expect("summary");
        assert!(summary.total_items > 40_000);
        assert!(summary.ebook_count > 2_000);

        let teachers = store.teachers(None).expect("teachers");
        assert!(!teachers.is_empty());
        assert!(teachers[0].is_featured);

        let ebooks = store
            .search_media(&SearchQuery {
                kind: MediaKind::Ebook,
                limit: 10,
                ..Default::default()
            })
            .expect("ebooks");
        assert_eq!(ebooks.items.len(), 10);
        assert!(ebooks.items.iter().all(Talk::is_ebook));

        let quick = store.quick_search("", 5).expect("quick");
        assert!(!quick.teachers.is_empty());
        assert!(!quick.collections.is_empty());

        // Enforce PRAGMA query_only = true
        assert!(
            store
                .conn
                .execute("DELETE FROM teachers WHERE id = -1", [])
                .is_err()
        );
    }
}
