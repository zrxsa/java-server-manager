pub mod filter;
pub mod ring_buffer;

pub use filter::{LogEntry, LogFilter, LogLevel, LogSource};
pub use ring_buffer::RingBuffer;

/// الحجم الافتراضي للـ Ring Buffer (عدد الأسطر)
pub const DEFAULT_BUFFER_CAPACITY: usize = 5_000;
