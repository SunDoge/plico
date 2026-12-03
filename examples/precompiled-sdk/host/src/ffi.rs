pub const ABI_VERSION: usize = 3;

unsafe extern "C" {
    pub fn plico_abi_version() -> usize;
    pub fn plico_run(
        data: *const u8,
        len: usize,
        callback: Option<extern "C" fn(usize, usize)>,
    ) -> isize;
    pub fn plico_update_view(window: usize, data: *const u8, len: usize) -> isize;
}
