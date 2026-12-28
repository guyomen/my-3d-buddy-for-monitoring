fn main() {
    // Sans ces lignes, une icône ou une page modifiée peut manquer dans l'exe : Cargo ne les surveille pas
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=../pages");
    tauri_build::build()
}
