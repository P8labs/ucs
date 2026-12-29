use crate::{RuntimeError, RuntimeResult, manifest::ResourceConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    pub memory_bytes: u64,
    pub cpu_percent: u32,
    pub max_tasks: u32,
}

impl ResourceLimits {
    pub fn new(config: &ResourceConfig) -> RuntimeResult<Self> {
        if !(16..=4096).contains(&config.memory_mb)
            || !(1..=800).contains(&config.cpu_percent)
            || !(1..=256).contains(&config.max_processes)
        {
            return Err(RuntimeError::InvalidResourceLimits);
        }

        Ok(Self {
            memory_bytes: u64::from(config.memory_mb) * 1024 * 1024,

            cpu_percent: config.cpu_percent,

            max_tasks: config.max_processes,
        })
    }

    pub fn properties(&self) -> Vec<String> {
        vec![
            format!("MemoryMax={}", self.memory_bytes,),
            format!("CPUQuota={}%", self.cpu_percent,),
            format!("TasksMax={}", self.max_tasks,),
            "MemorySwapMax=0".into(),
        ]
    }
}
