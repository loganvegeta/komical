use crate::config::KomicalConfig;
use rusqlite::{Connection, Result, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub manga_id: String,
    pub title: String,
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
}
