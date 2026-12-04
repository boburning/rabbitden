fn main() {
    #[cfg(feature = "shell")]
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .build();
}
