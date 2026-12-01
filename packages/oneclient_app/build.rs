fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/icon.ico");

        let version = env!("CARGO_PKG_VERSION");
        res.set("CompanyName", "Rustcraft");
        res.set("ProductName", "Rustcraft");
        res.set("FileDescription", "Rustcraft");
        res.set("LegalCopyright", "© 2026 Rustcraft contributors");
        // The packager and CI still ship this exact binary name.
        res.set("OriginalFilename", "oneclient_app.exe");
        res.set("InternalName", "oneclient_app");
        res.set("FileVersion", version);
        res.set("ProductVersion", version);

        res.compile()
            .expect("failed to embed Windows icon resource");
    }
}
