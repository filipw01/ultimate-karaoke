//! Not from C#. Where the user's data folder is, is not tested: nothing here may touch it.

use uk_store::AppPaths;

use crate::temp_dir;

#[test]
fn folders_are_created() {
    let dir = temp_dir();
    let data = dir.path().join(AppPaths::APP_FOLDER);

    let paths = AppPaths::below(&data).unwrap();

    for folder in [&paths.data, &paths.settings, &paths.logs, &paths.cache] {
        assert!(folder.is_dir(), "{}", folder.display());
    }
    assert_eq!(data.join("settings"), paths.settings);
    assert_eq!(data.join("library.db"), paths.library_database());
    assert_eq!(data.join("sidecars"), paths.sidecars());
    assert_eq!(paths, AppPaths::below(&data).unwrap());
}
