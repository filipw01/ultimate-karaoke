fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=src/view.cpp");
        cc::Build::new().cpp(true).file("src/view.cpp").flag_if_supported("/EHsc").compile("uk_view");
        for library in ["dcomp", "d3d11", "user32"] {
            println!("cargo:rustc-link-lib={library}");
        }
    }
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/view.m");
        cc::Build::new().file("src/view.m").flag("-fobjc-arc").compile("uk_view");
        for framework in ["AppKit", "QuartzCore", "WebKit"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
