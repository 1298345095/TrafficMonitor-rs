//! Windows-to-I/O error conversion shared by collection and service adapters.
use std::io;

/// Retains the existing mapping of the HRESULT's low word to an OS error code.
#[allow(clippy::needless_pass_by_value, reason = "Result::map_err conversion")]
pub(crate) fn win(error: windows_result::Error) -> io::Error {
    io::Error::from_raw_os_error(error.code().0 & 0xffff)
}
