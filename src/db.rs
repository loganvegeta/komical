use crate::config::KomicalConfig;
use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub manga_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadingPosition {
    pub manga_id: String,
    pub chapter_id: String,
    pub page: u32,
    pub scroll_y: u32,
    pub zoom: f32,
    pub view_mode: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MangaProfile {
    pub manga_id: String,
    pub tags: String,
    pub collection: String,
    pub notes: String,
    pub rating: u8,
    pub favorite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryBackup {
    pub bookmarks: Vec<Bookmark>,
    pub read_chapters: Vec<(String, String, String)>,
    pub positions: Vec<ReadingPosition>,
    pub profiles: Vec<MangaProfile>,
    pub config: KomicalConfig,
}

pub struct DbClient {
    conn: Connection,
}

impl DbClient {
    pub fn new() -> Result<Self> {
        let config = KomicalConfig::load();
        let db_path = config.db_path();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).unwrap_or(());
        }
        let conn = Connection::open(db_path)?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS bookmarks (
                manga_id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                added_at DATETIME DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS read_chapters (
                manga_id TEXT NOT NULL,
                chapter_id TEXT NOT NULL,
                manga_title TEXT NOT NULL DEFAULT 'Unknown',
                read_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY (manga_id, chapter_id)
            )",
            [],
        )?;

        // Ensure migration for existing DB
        let _ = conn.execute(
            "ALTER TABLE read_chapters ADD COLUMN manga_title TEXT NOT NULL DEFAULT 'Unknown'",
            [],
        );

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS reading_positions (
                manga_id TEXT PRIMARY KEY, chapter_id TEXT NOT NULL,
                page INTEGER NOT NULL, scroll_y INTEGER NOT NULL,
                zoom REAL NOT NULL, view_mode TEXT NOT NULL,
                updated_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS manga_profiles (
                manga_id TEXT PRIMARY KEY, tags TEXT NOT NULL DEFAULT '',
                collection_name TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
                rating INTEGER NOT NULL DEFAULT 0, favorite INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS latest_seen (
                manga_id TEXT PRIMARY KEY, chapter_id TEXT NOT NULL
            );",
        )?;
        let _ = conn.execute(
            "ALTER TABLE reading_positions ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0",
            [],
        );

        Ok(Self { conn })
    }

    pub fn mark_chapter_read(
        &self,
        manga_id: &str,
        manga_title: &str,
        chapter_id: &str,
        read: bool,
    ) -> Result<()> {
        if read {
            self.conn.execute(
                "INSERT OR IGNORE INTO read_chapters (manga_id, chapter_id, manga_title) VALUES (?1, ?2, ?3)",
                params![manga_id, chapter_id, manga_title],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM read_chapters WHERE manga_id = ?1 AND chapter_id = ?2",
                params![manga_id, chapter_id],
            )?;
        }
        Ok(())
    }

    pub fn mark_chapters_read_batch(
        &self,
        manga_id: &str,
        manga_title: &str,
        chapter_ids: Vec<String>,
        read: bool,
    ) -> Result<()> {
        let mut stmt = if read {
            self.conn.prepare("INSERT OR IGNORE INTO read_chapters (manga_id, chapter_id, manga_title) VALUES (?1, ?2, ?3)")?
        } else {
            self.conn
                .prepare("DELETE FROM read_chapters WHERE manga_id = ?1 AND chapter_id = ?2")?
        };

        for chapter_id in chapter_ids {
            stmt.execute(params![manga_id, chapter_id, manga_title])?;
        }
        Ok(())
    }

    pub fn get_read_chapters(&self, manga_id: &str) -> Result<std::collections::HashSet<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT chapter_id FROM read_chapters WHERE manga_id = ?1")?;
        let rows = stmt.query_map(params![manga_id], |row| row.get(0))?;

        let mut read_chapters = std::collections::HashSet::new();
        for r in rows {
            if let Ok(id) = r {
                read_chapters.insert(id);
            }
        }
        Ok(read_chapters)
    }

    pub fn add_bookmark(&self, manga_id: &str, title: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO bookmarks (manga_id, title, added_at) VALUES (?1, ?2, datetime('now'))",
            params![manga_id, title],
        )?;
        Ok(())
    }

    pub fn remove_bookmark(&self, manga_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM bookmarks WHERE manga_id = ?1",
            params![manga_id],
        )?;
        Ok(())
    }

    pub fn get_bookmarks(&self) -> Result<Vec<Bookmark>> {
        let mut stmt = self
            .conn
            .prepare("SELECT manga_id, title FROM bookmarks ORDER BY added_at DESC")?;
        let bookmark_iter = stmt.query_map([], |row| {
            Ok(Bookmark {
                manga_id: row.get(0)?,
                title: row.get(1)?,
            })
        })?;

        let mut bookmarks = Vec::new();
        for b in bookmark_iter {
            if let Ok(bookmark) = b {
                bookmarks.push(bookmark);
            }
        }
        Ok(bookmarks)
    }

    pub fn get_history(&self) -> Result<Vec<Bookmark>> {
        let mut stmt = self.conn.prepare(
            "SELECT manga_id, manga_title, MAX(read_at) as last_read 
             FROM read_chapters 
             WHERE manga_title != 'Unknown' 
             GROUP BY manga_id, manga_title 
             ORDER BY last_read DESC LIMIT 50",
        )?;
        let history_iter = stmt.query_map([], |row| {
            Ok(Bookmark {
                manga_id: row.get(0)?,
                title: row.get(1)?,
            })
        })?;

        let mut history = Vec::new();
        for h in history_iter {
            if let Ok(item) = h {
                history.push(item);
            }
        }
        Ok(history)
    }

    pub fn get_total_chapters_read(&self) -> Result<u32> {
        let mut stmt = self.conn.prepare("SELECT COUNT(*) FROM read_chapters")?;
        let count: u32 = stmt.query_row([], |row| row.get(0))?;
        Ok(count)
    }

    pub fn save_position(&self, position: &ReadingPosition) -> Result<()> {
        let updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_micros() as i64);
        self.conn.execute(
            "INSERT INTO reading_positions (manga_id, chapter_id, page, scroll_y, zoom, view_mode, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(manga_id) DO UPDATE SET chapter_id=excluded.chapter_id,
             page=excluded.page, scroll_y=excluded.scroll_y, zoom=excluded.zoom,
             view_mode=excluded.view_mode, updated_at=excluded.updated_at",
            params![
                position.manga_id,
                position.chapter_id,
                position.page,
                position.scroll_y,
                position.zoom,
                position.view_mode,
                updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_position(&self, manga_id: &str) -> Result<Option<ReadingPosition>> {
        let mut stmt = self.conn.prepare(
            "SELECT manga_id, chapter_id, page, scroll_y, zoom, view_mode
             FROM reading_positions WHERE manga_id=?1",
        )?;
        let mut rows = stmt.query_map([manga_id], |row| {
            Ok(ReadingPosition {
                manga_id: row.get(0)?,
                chapter_id: row.get(1)?,
                page: row.get(2)?,
                scroll_y: row.get(3)?,
                zoom: row.get(4)?,
                view_mode: row.get(5)?,
            })
        })?;
        rows.next().transpose()
    }

    pub fn clear_position(&self, manga_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM reading_positions WHERE manga_id = ?1",
            params![manga_id],
        )?;
        Ok(())
    }

    pub fn get_all_positions(&self) -> Result<Vec<ReadingPosition>> {
        let mut stmt = self.conn.prepare(
            "SELECT manga_id, chapter_id, page, scroll_y, zoom, view_mode FROM reading_positions ORDER BY updated_at DESC, rowid DESC",
        )?;
        stmt.query_map([], |row| {
            Ok(ReadingPosition {
                manga_id: row.get(0)?,
                chapter_id: row.get(1)?,
                page: row.get(2)?,
                scroll_y: row.get(3)?,
                zoom: row.get(4)?,
                view_mode: row.get(5)?,
            })
        })?
        .collect()
    }

    pub fn get_profile(&self, manga_id: &str) -> Result<MangaProfile> {
        let mut stmt = self.conn.prepare(
            "SELECT manga_id, tags, collection_name, notes, rating, favorite FROM manga_profiles WHERE manga_id=?1",
        )?;
        let mut rows = stmt.query_map([manga_id], |row| {
            Ok(MangaProfile {
                manga_id: row.get(0)?,
                tags: row.get(1)?,
                collection: row.get(2)?,
                notes: row.get(3)?,
                rating: row.get(4)?,
                favorite: row.get(5)?,
            })
        })?;
        Ok(rows.next().transpose()?.unwrap_or(MangaProfile {
            manga_id: manga_id.to_string(),
            ..Default::default()
        }))
    }

    pub fn save_profile(&self, profile: &MangaProfile) -> Result<()> {
        self.conn.execute(
            "INSERT INTO manga_profiles VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(manga_id) DO UPDATE SET tags=excluded.tags,
             collection_name=excluded.collection_name, notes=excluded.notes,
             rating=excluded.rating, favorite=excluded.favorite",
            params![
                profile.manga_id,
                profile.tags,
                profile.collection,
                profile.notes,
                profile.rating,
                profile.favorite
            ],
        )?;
        Ok(())
    }

    pub fn get_all_profiles(&self) -> Result<Vec<MangaProfile>> {
        let mut stmt = self.conn.prepare(
            "SELECT manga_id, tags, collection_name, notes, rating, favorite FROM manga_profiles",
        )?;
        stmt.query_map([], |row| {
            Ok(MangaProfile {
                manga_id: row.get(0)?,
                tags: row.get(1)?,
                collection: row.get(2)?,
                notes: row.get(3)?,
                rating: row.get(4)?,
                favorite: row.get(5)?,
            })
        })?
        .collect()
    }

    pub fn get_latest_seen(&self, manga_id: &str) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT chapter_id FROM latest_seen WHERE manga_id=?1")?;
        let mut rows = stmt.query_map([manga_id], |row| row.get(0))?;
        rows.next().transpose()
    }

    pub fn record_latest_seen(&self, manga_id: &str, chapter_id: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO latest_seen VALUES (?1, ?2) ON CONFLICT(manga_id) DO UPDATE SET chapter_id=excluded.chapter_id",
            params![manga_id, chapter_id],
        )?;
        Ok(())
    }

    pub fn backup(&self, config: KomicalConfig) -> Result<LibraryBackup> {
        let mut stmt = self
            .conn
            .prepare("SELECT manga_id, chapter_id, manga_title FROM read_chapters")?;
        let read_chapters = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<Vec<_>>>()?;
        Ok(LibraryBackup {
            bookmarks: self.get_bookmarks()?,
            read_chapters,
            positions: self.get_all_positions()?,
            profiles: self.get_all_profiles()?,
            config,
        })
    }

    pub fn restore(&self, backup: &LibraryBackup) -> Result<()> {
        for bookmark in &backup.bookmarks {
            self.add_bookmark(&bookmark.manga_id, &bookmark.title)?;
        }
        for (manga_id, chapter_id, title) in &backup.read_chapters {
            self.mark_chapter_read(manga_id, title, chapter_id, true)?;
        }
        for position in &backup.positions {
            self.save_position(position)?;
        }
        for profile in &backup.profiles {
            self.save_profile(profile)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_position_can_be_loaded_and_cleared() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE reading_positions (manga_id TEXT PRIMARY KEY, chapter_id TEXT, page INTEGER, scroll_y INTEGER, zoom REAL, view_mode TEXT, updated_at INTEGER NOT NULL DEFAULT 0)").unwrap();
        let db = DbClient { conn };
        let position = ReadingPosition {
            manga_id: "manga-1".into(),
            chapter_id: "chapter-2".into(),
            page: 7,
            scroll_y: 13,
            zoom: 1.2,
            view_mode: "width".into(),
        };
        db.save_position(&position).unwrap();
        let loaded = db.get_position("manga-1").unwrap().unwrap();
        assert_eq!(loaded.chapter_id, "chapter-2");
        assert_eq!(loaded.page, 7);
        assert_eq!(db.get_all_positions().unwrap().len(), 1);
        let mut second = position.clone();
        second.manga_id = "manga-2".into();
        db.save_position(&second).unwrap();
        assert_eq!(db.get_all_positions().unwrap()[0].manga_id, "manga-2");
        db.clear_position("manga-1").unwrap();
        assert!(db.get_position("manga-1").unwrap().is_none());
    }
}
