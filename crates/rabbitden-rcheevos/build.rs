fn main() {
    println!("cargo:rerun-if-changed=vendor");
    println!("cargo:rerun-if-changed=src/cartridge.c");
    println!("cargo:rerun-if-changed=src/retroarch_login.c");
    let mut build = cc::Build::new();
    build
        .include("vendor/include")
        .define("RC_HASH_NO_DISC", None)
        .define("RC_HASH_NO_ENCRYPTED", None)
        .define("RC_NO_THREADS", None)
        .files([
            "vendor/src/rhash/hash.c",
            "vendor/src/rhash/hash_rom.c",
            "vendor/src/rhash/hash_zip.c",
            "vendor/src/rhash/md5.c",
            "vendor/src/rc_compat.c",
            "src/cartridge.c",
        ]);
    if std::env::var_os("CARGO_FEATURE_RETROARCH_LOGIN").is_some() {
        build.files([
            "vendor/src/rapi/rc_api_common.c",
            "vendor/src/rapi/rc_api_user.c",
            "vendor/src/rc_util.c",
            "src/retroarch_login.c",
        ]);
    }
    build.compile("rabbitden_rcheevos");
}
