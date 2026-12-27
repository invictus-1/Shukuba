//! The parts of Hikyaku's engine that are written in C++. The same flags as in its own build.rs.
fn main() {
    let h = "../../../飛脚"; for f in ["native/legacy.cpp", "native/windows.cpp", "native/volume.cpp", "native/recycle.cpp", "vendor/HashLib4CPP", "src"] { println!("cargo:rerun-if-changed={h}/{f}"); }
    cc::Build::new().cpp(true).file(format!("{h}/native/legacy.cpp")).flag("/EHsc").flag("/std:c++14").warnings(false).compile("legacy");
    cc::Build::new().cpp(true).files(["windows", "volume", "recycle"].map(|f| format!("{h}/native/{f}.cpp"))).flag("/EHsc").flag("/guard:cf").flag("/std:c++17").compile("native");
    for l in ["ole32", "oleaut32", "uuid", "shell32", "user32", "gdi32"] { println!("cargo:rustc-link-lib={l}"); }
}
