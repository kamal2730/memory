use rusqlite::{Connection, params};
use std::sync::Mutex;

use crate::domain::error::EngineError;
use crate::domain::model::{ExcuseEntry, TaskItem};
use crate::domain::ports::MemoryRepository;

pub struct SqliteMemoryRepository {
    conn: Mutex<Connection>,
}

impl SqliteMemoryRepository {
    pub fn open(path: &str) -> Result<Self, EngineError> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        Self::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn migrate(conn: &mut Connection) -> Result<(), EngineError> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at INTEGER NOT NULL DEFAULT (unixepoch())
            );
            ",
        )?;

        let version: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;

        if version < 1 {
            let tx = conn.transaction()?;
            tx.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS tasks (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    title TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'pending',
                    postpone_count INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL DEFAULT (unixepoch())
                );
                CREATE TABLE IF NOT EXISTS excuses (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    task_id INTEGER REFERENCES tasks(id) ON DELETE SET NULL,
                    excuse_text TEXT NOT NULL,
                    created_at INTEGER NOT NULL DEFAULT (unixepoch())
                );
                ",
            )?;
            tx.execute("INSERT INTO schema_migrations (version) VALUES (1)", [])?;
            tx.commit()?;
        }

        Ok(())
    }
}

impl MemoryRepository for SqliteMemoryRepository {
    fn save_task(&self, title: &str) -> Result<i64, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO tasks (title, status, postpone_count) VALUES (?1, 'pending', 0)",
            params![title],
        )?;
        Ok(conn.last_insert_rowid())
    }

    fn fetch_tasks(&self) -> Result<Vec<TaskItem>, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        let mut stmt =
            conn.prepare("SELECT id, title, status, postpone_count FROM tasks ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(TaskItem {
                id: row.get(0)?,
                title: row.get(1)?,
                status: row.get(2)?,
                postpone_count: row.get(3)?,
            })
        })?;

        let mut tasks = Vec::new();
        for task in rows {
            tasks.push(task?);
        }
        Ok(tasks)
    }

    fn log_excuse(&self, task_id: Option<i64>, excuse_text: &str) -> Result<i64, EngineError> {
        let mut conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO excuses (task_id, excuse_text) VALUES (?1, ?2)",
            params![task_id, excuse_text],
        )?;
        let excuse_id = tx.last_insert_rowid();
        if let Some(tid) = task_id {
            tx.execute(
                "UPDATE tasks SET postpone_count = postpone_count + 1 WHERE id = ?1",
                params![tid],
            )?;
        }
        tx.commit()?;
        Ok(excuse_id)
    }

    fn fetch_excuses(&self) -> Result<Vec<ExcuseEntry>, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        let mut stmt = conn
            .prepare("SELECT id, task_id, excuse_text, created_at FROM excuses ORDER BY id DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(ExcuseEntry {
                id: row.get(0)?,
                task_id: row.get(1)?,
                excuse_text: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;

        let mut excuses = Vec::new();
        for excuse in rows {
            excuses.push(excuse?);
        }
        Ok(excuses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_and_excuse_persistence() {
        let repo = SqliteMemoryRepository::open(":memory:").unwrap();
        let task_id = repo.save_task("Finish OS assignment").unwrap();
        let excuse_id = repo
            .log_excuse(Some(task_id), "Too tired after lab")
            .unwrap();

        let tasks = repo.fetch_tasks().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Finish OS assignment");
        assert_eq!(tasks[0].postpone_count, 1);

        let excuses = repo.fetch_excuses().unwrap();
        assert_eq!(excuses.len(), 1);
        assert_eq!(excuses[0].id, excuse_id);
        assert_eq!(excuses[0].excuse_text, "Too tired after lab");
    }

    #[test]
    fn test_foreign_keys_and_migrations() {
        let repo = SqliteMemoryRepository::open(":memory:").unwrap();
        assert!(repo.log_excuse(Some(999), "orphan").is_err());
        assert_eq!(repo.fetch_excuses().unwrap().len(), 0);
        let _ = SqliteMemoryRepository::open(":memory:").unwrap();
    }
}
