use rusqlite::{params, Connection};
use std::sync::Mutex;

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum EngineError {
    #[error("Database error: {reason}")]
    DatabaseError { reason: String },
    #[error("Engine lock poisoned")]
    LockPoisoned,
}

impl From<rusqlite::Error> for EngineError {
    fn from(err: rusqlite::Error) -> Self {
        EngineError::DatabaseError {
            reason: err.to_string(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TaskItem {
    pub id: i64,
    pub title: String,
    pub status: String,
    pub postpone_count: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ExcuseEntry {
    pub id: i64,
    pub task_id: Option<i64>,
    pub excuse_text: String,
    pub created_at: i64,
}

#[derive(uniffi::Object)]
pub struct CoreEngine {
    conn: Mutex<Connection>,
    pub(crate) llm: Mutex<crate::llm::LlmState>,
}

#[uniffi::export]
impl CoreEngine {
    /// Opens (or creates) the SQLite database at `db_path` and initializes tables.
    #[uniffi::constructor]
    pub fn new(db_path: String) -> Result<Self, EngineError> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                postpone_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS excuses (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER,
                excuse_text TEXT NOT NULL,
                created_at INTEGER NOT NULL DEFAULT (unixepoch())
            );
            ",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
            llm: Mutex::new(crate::llm::LlmState::default()),
        })
    }

    pub fn save_task(&self, title: String) -> Result<i64, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO tasks (title, status, postpone_count) VALUES (?1, 'pending', 0)",
            params![title],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn fetch_tasks(&self) -> Result<Vec<TaskItem>, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, title, status, postpone_count FROM tasks ORDER BY id DESC",
        )?;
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

    pub fn log_excuse(&self, task_id: Option<i64>, excuse_text: String) -> Result<i64, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO excuses (task_id, excuse_text) VALUES (?1, ?2)",
            params![task_id, excuse_text],
        )?;
        if let Some(tid) = task_id {
            conn.execute(
                "UPDATE tasks SET postpone_count = postpone_count + 1 WHERE id = ?1",
                params![tid],
            )?;
        }
        Ok(conn.last_insert_rowid())
    }

    pub fn fetch_excuses(&self) -> Result<Vec<ExcuseEntry>, EngineError> {
        let conn = self.conn.lock().map_err(|_| EngineError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, task_id, excuse_text, created_at FROM excuses ORDER BY id DESC",
        )?;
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
        let engine = CoreEngine::new(":memory:".to_string()).unwrap();
        let task_id = engine.save_task("Finish OS assignment".to_string()).unwrap();
        engine
            .log_excuse(Some(task_id), "Too tired after lab".to_string())
            .unwrap();

        let tasks = engine.fetch_tasks().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Finish OS assignment");
        assert_eq!(tasks[0].postpone_count, 1);

        let excuses = engine.fetch_excuses().unwrap();
        assert_eq!(excuses.len(), 1);
        assert_eq!(excuses[0].excuse_text, "Too tired after lab");
    }
}