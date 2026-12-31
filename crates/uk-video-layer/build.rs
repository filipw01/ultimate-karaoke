fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/view.m");
        cc::Build::new().file("src/view.m").flag("-fobjc-arc").compile("uk_view");
        for framework in ["AppKit", "QuartzCore", "WebKit"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
