//! 파일 · 폴더를 통째로 복사하고 옮긴다. 있는 것을 덮어쓰지 않고, 실패하면 반쪽짜리를 남기지 않는다.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tting_task_manager_platform::{copy_link, rename_new};

/// 다 되기 전까지 쓰는 이름. 같은 폴더에 있어야 마지막에 이름만 바꿔 제자리에 놓을 수 있다.
pub(crate) fn part_of(p: &Path) -> PathBuf {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    p.with_file_name(format!(".tting-part-{n:x}"))
}

fn copy_into(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.is_symlink() {
        copy_link(from, to)
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_into(&e.path(), &to.join(e.file_name()))?;
        }
        fs::set_permissions(to, meta.permissions())
    } else if meta.is_file() {
        fs::copy(from, to).map(|_| ())
    } else {
        Err(io::ErrorKind::Unsupported.into())
    }
}

fn remove(p: &Path) -> io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

pub(crate) fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let part = part_of(to);
    let done = copy_into(from, &part).and_then(|()| rename_new(&part, to));
    if done.is_err() {
        let _ = remove(&part);
    }
    done
}

/// 다른 디스크로는 이름 바꾸기가 안 된다: 다 복사한 뒤에만 원래 것을 지운다.
pub(crate) fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match rename_new(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_new(from, to)?;
            remove(from)
        }
        r => r,
    }
}
