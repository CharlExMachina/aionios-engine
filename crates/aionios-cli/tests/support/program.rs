use std::ffi::OsString;
use std::path::Path;
use std::{env, fs};

pub fn invoked_as(name: &str) -> bool {
    env::args_os()
        .next()
        .is_some_and(|a| Path::new(&a).file_stem().is_some_and(|s| s == name))
}

pub fn install(dir: &Path, name: &str) {
    let path = dir.join(format!("{name}{}", env::consts::EXE_SUFFIX));
    fs::copy(env::current_exe().unwrap(), path).unwrap();
}

pub fn search_path_with(dir: &Path) -> OsString {
    let rest = env::var_os("PATH").unwrap();
    env::join_paths(std::iter::once(dir.to_path_buf()).chain(env::split_paths(&rest))).unwrap()
}
