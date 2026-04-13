pub struct GcRuntime {
    pub heap_size: usize,
    pub threshold: usize,
}

impl GcRuntime {
    pub fn new() -> Self {
        GcRuntime {
            heap_size: 0,
            threshold: 8 * 1024 * 1024, // 8MB
        }
    }
}
