fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .set("ProductName", "Engram")
            .set("FileDescription", "Engram Desktop")
            .compile()
            .unwrap();
    }
}
