fn main() {
    println!("cargo:rerun-if-changed=vendor");
    println!("cargo:rerun-if-changed=src/cartridge.c");
    cc::Build::new()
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
        ])
        .compile("rabbitden_rcheevos");
}
