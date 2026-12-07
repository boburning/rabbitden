fn main() {
    println!("cargo:rerun-if-changed=vendor");
    println!("cargo:rerun-if-changed=src/cartridge.c");
    println!("cargo:rerun-if-changed=src/login.c");
    println!("cargo:rerun-if-changed=src/trigger.c");
    cc::Build::new()
        .include("vendor/include")
        .include("vendor/src")
        .define("RC_HASH_NO_DISC", None)
        .define("RC_HASH_NO_ENCRYPTED", None)
        .define("RC_NO_THREADS", None)
        .files([
            "vendor/src/rhash/hash.c",
            "vendor/src/rhash/hash_rom.c",
            "vendor/src/rhash/hash_zip.c",
            "vendor/src/rhash/md5.c",
            "vendor/src/rc_compat.c",
            "vendor/src/rc_util.c",
            "vendor/src/rapi/rc_api_common.c",
            "vendor/src/rapi/rc_api_user.c",
            "vendor/src/rcheevos/alloc.c",
            "vendor/src/rcheevos/condition.c",
            "vendor/src/rcheevos/condset.c",
            "vendor/src/rcheevos/consoleinfo.c",
            "vendor/src/rcheevos/memref.c",
            "vendor/src/rcheevos/operand.c",
            "vendor/src/rcheevos/rc_validate.c",
            "vendor/src/rcheevos/trigger.c",
            "vendor/src/rcheevos/value.c",
            "src/cartridge.c",
            "src/login.c",
            "src/trigger.c",
        ])
        .compile("rabbitden_rcheevos");
}
