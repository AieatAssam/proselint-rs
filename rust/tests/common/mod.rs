use std::io::{ErrorKind, Write};
use std::process::Child;

/// Sends `input` and closes stdin. The CLI may exit on a configuration error
/// before reading stdin, so a broken pipe is not a test failure.
pub fn write_stdin(child: &mut Child, input: &[u8]) {
    match child.stdin.take().expect("piped stdin").write_all(input) {
        Err(error) if error.kind() == ErrorKind::BrokenPipe => {}
        result => result.expect("write stdin"),
    }
}
