use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

fn check_existing(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "o caminho precisa ser um arquivo regular",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn open_regular(path: &Path, write: bool, append: bool) -> io::Result<File> {
    check_existing(path)?;
    let mut options = OpenOptions::new();
    if write {
        // Truncate only after checking the opened file.
        options.write(true).create(true).append(append);
    } else {
        options.read(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "o caminho precisa ser um arquivo regular",
        ));
    }
    if write && !append {
        file.set_len(0)?;
    }
    Ok(file)
}

pub(crate) fn open_regular_read(path: &Path) -> io::Result<File> {
    open_regular(path, false, false)
}

pub(crate) fn open_regular_write(path: &Path, append: bool) -> io::Result<File> {
    open_regular(path, true, append)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn rejects_pipes_and_symlinks_before_reading_or_truncating() {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "potoo-regular-files-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let pipe = root.join("pipe");
        let name = CString::new(pipe.as_os_str().as_bytes()).unwrap();
        // The path is a valid, NUL-terminated string for the duration of the call.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        assert!(open_regular_read(&pipe).is_err());
        assert!(open_regular_write(&pipe, false).is_err());
        let file = root.join("data");
        fs::write(&file, "preserved").unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(open_regular_write(&link, false).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "preserved");
        open_regular_write(&file, false).unwrap();
        assert!(fs::read(&file).unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
