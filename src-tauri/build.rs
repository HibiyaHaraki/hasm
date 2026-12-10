fn main() {
    // tauri-build >= 2.8 compiles the Windows resource (icon, version info, and the
    // app manifest with the Common-Controls v6 dependency) for every target via
    // `compile_for_everything`, including lib unit-test and integration-test
    // binaries. Adding extra `/MANIFEST:EMBED` linker args here would embed a
    // second RT_MANIFEST and fail linking with CVTRES CVT1100 / LNK1123.
    tauri_build::build();
}
