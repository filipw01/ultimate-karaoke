use std::path::Path;

fn main() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../local/audio/stretch-src");
    assert!(src.join("rubberband").exists(), "run fetch-sources.sh first");
    println!("cargo::rerun-if-changed=src/signalsmith.cpp");
    cc::Build::new().cpp(true).std("c++14").file("src/signalsmith.cpp").include(src.join("signalsmith-stretch")).include(&src).warnings(false).compile("signalsmith");
    cc::Build::new()
        .cpp(true)
        .std("c++14")
        .file(src.join("rubberband/single/RubberBandSingle.cpp"))
        .define("USE_PTHREADS", None)
        .define("HAVE_POSIX_MEMALIGN", None)
        .flag_if_supported("-ffast-math")
        .warnings(false)
        .compile("rubberband");
}
