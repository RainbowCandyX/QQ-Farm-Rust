use std::collections::HashMap;
use tokio::task::JoinHandle;

/// Named timer scheduler that prevents overlapping execution
#[allow(dead_code)]
pub struct Scheduler {
    tasks: HashMap<String, ScheduledTask>,
}

#[allow(dead_code)]
struct ScheduledTask {
    handle: JoinHandle<()>,
    running: bool,
}

#[allow(dead_code)]
impl Scheduler {
    pub fn new() -> Self {
        Self {
            tasks: HashMap::new(),
        }
    }

    /// Cancel a named task
    pub fn cancel(&mut self, name: &str) {
        if let Some(task) = self.tasks.remove(name) {
            task.handle.abort();
        }
    }

    /// Cancel all tasks
    pub fn cancel_all(&mut self) {
        for (_, task) in self.tasks.drain() {
            task.handle.abort();
        }
    }

    /// Register a task handle
    pub fn register(&mut self, name: &str, handle: JoinHandle<()>) {
        // Cancel existing task with same name
        self.cancel(name);
        self.tasks.insert(
            name.to_string(),
            ScheduledTask {
                handle,
                running: false,
            },
        );
    }

    /// Get a snapshot of all running tasks
    pub fn snapshot(&self) -> Vec<String> {
        self.tasks.keys().cloned().collect()
    }
}

impl Drop for Scheduler {
    fn drop(&mut self) {
        self.cancel_all();
    }
}
